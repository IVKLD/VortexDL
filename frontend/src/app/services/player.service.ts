import { HttpErrorResponse } from '@angular/common/http';
import { computed, effect, inject, Injectable, NgZone, signal } from '@angular/core';
import { PlayableTrack } from '@shared/models/music-track.model';
import { parseErrorMessage } from '@shared/error-utils';
import { NotificationService } from './notification.service';
import { AudioEngineService } from './player/audio-engine.service';
import { PlayerQueueService } from './player/player-queue.service';
import { MediaSessionManagerService } from './player/media-session-manager.service';
import { PlayerStreamProbeService } from './player/stream-probe.service';

export interface PlaylistContext {
    id: string;
    permalinkUrl: string;
}

@Injectable({
    providedIn: 'root'
})
export class PlayerService {
    private readonly _notification = inject(NotificationService);
    private readonly zone = inject(NgZone);

    private readonly audioEngine = inject(AudioEngineService);
    private readonly queueService = inject(PlayerQueueService);
    private readonly mediaSession = inject(MediaSessionManagerService);
    private readonly streamProbe = inject(PlayerStreamProbeService);

    private playbackGeneration = 0;
    private sourceGeneration = 0;
    private failedGeneration = -1;


    public readonly currentTrack = signal<PlayableTrack | null>(null);
    public readonly currentPlaylist = signal<PlaylistContext | null>(null);
    public readonly loadingTrackId = signal<number | null>(null);

    public readonly queue = this.queueService.queue;
    public readonly shuffle = this.queueService.shuffle;

    public readonly isPlaying = this.audioEngine.isPlaying;
    public readonly progress = this.audioEngine.progress;
    public readonly duration = computed(() => {
        const audioDuration = this.audioEngine.duration();
        if (audioDuration > 0) {
            return audioDuration;
        }
        const trackDurationMs = this.currentTrack()?.duration;
        return trackDurationMs && trackDurationMs > 0 ? trackDurationMs / 1000 : 0;
    });
    public readonly volume = this.audioEngine.volume;

    constructor() {
        this.setupAudioEngineCallbacks();
        this.setupMediaSession();
        this.setupKeyboardShortcuts();

        effect(() => {
            const track = this.currentTrack();
            this.mediaSession.updateMetadata(track);
        });

        effect(() => {
            const playing = this.isPlaying();
            this.mediaSession.updatePlaybackState(playing);
        });
    }

    private setupAudioEngineCallbacks(): void {
        this.audioEngine.onEnded = () => this.next();
        this.audioEngine.onError = (err) => {
            const current = this.currentTrack();
            if (current) {
                this.handlePlaybackError(current, err, 'Audio playback failed', this.sourceGeneration);
            }
        };
    }

    private setupMediaSession(): void {
        this.mediaSession.initHandlers({
            onPlay: () => this.togglePlay(),
            onPause: () => this.togglePlay(),
            onPreviousTrack: () => this.previous(),
            onNextTrack: () => this.next(),
        });
    }

    private setupKeyboardShortcuts(): void {
        this.zone.runOutsideAngular(() => {
            window.addEventListener('keydown', (event: KeyboardEvent) => {
                if (event.code === 'Space') {
                    const target = event.target as HTMLElement;
                    if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) {
                        return;
                    }
                    if (this.currentTrack()) {
                        event.preventDefault();
                        this.zone.run(() => {
                            this.togglePlay();
                        });
                    }
                }
            });
        });
    }

    private buildStreamUrl(track: PlayableTrack): string {
        return track.permalinkUrl
            ? `/api/stream/${track.id}?url=${encodeURIComponent(track.permalinkUrl)}`
            : `/api/stream/${track.id}`;
    }

    private getErrorName(error: unknown): string | undefined {
        if (typeof error === 'object' && error !== null && 'name' in error) {
            const name = (error as { name?: unknown }).name;
            return typeof name === 'string' ? name : undefined;
        }
        return undefined;
    }

    private handlePlaybackError(track: PlayableTrack, error: unknown, prefix: string, generation: number): void {
        if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) {
            return;
        }

        const errorName = this.getErrorName(error);
        if (errorName === 'AbortError') {
            return;
        }

        if (this.failedGeneration === generation) {
            return;
        }
        this.failedGeneration = generation;

        console.error(`${prefix} for "${track.artist} - ${track.title}" (id=${track.id}):`, error);
        this.audioEngine.stop();
        this.currentTrack.set(null);
        this.loadingTrackId.set(null);

        if (errorName === 'NotAllowedError') {
            this._notification.error(`${prefix}: ${parseErrorMessage(error, 'Unknown error')}`);
            return;
        }

        void this.resolvePlaybackErrorMessage(track, error).then((detail) => {
            if (generation !== this.playbackGeneration) {
                return;
            }
            this._notification.error(`${prefix}: ${detail}`);
        });
    }

    private async resolvePlaybackErrorMessage(track: PlayableTrack, originalError: unknown): Promise<string> {
        const originalMessage = parseErrorMessage(originalError, 'Unknown error');
        try {
            await this.streamProbe.probe(track);
            return originalMessage;
        } catch (probeError) {
            if (probeError instanceof HttpErrorResponse && probeError.status > 0) {
                return parseErrorMessage(probeError, originalMessage);
            }
            return originalMessage;
        }
    }

    private playSource(track: PlayableTrack, src: string, generation: number): void {
        if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) {
            return;
        }

        this.sourceGeneration = generation;
        this.loadingTrackId.set(track.id);

        this.audioEngine.playSource(src)
            .then(() => {
                if (generation === this.playbackGeneration && this.currentTrack()?.id === track.id) {
                    this.loadingTrackId.set(null);
                }
            })
            .catch(err => {
                if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) {
                    return;
                }
                this.loadingTrackId.set(null);
                if (err?.name !== 'AbortError') {
                    this.handlePlaybackError(track, err, 'Playback failed', generation);
                }
            });
    }

    public get audio(): HTMLAudioElement {
        return this.audioEngine.audio;
    }

    public setVolume(value: number): void {
        this.audioEngine.setVolume(value);
    }

    public toggleMute(): void {
        this.audioEngine.toggleMute();
    }


    public toggleShuffle(): void {
        this.queueService.toggleShuffle(this.currentTrack());
    }

    public setQueue(tracks: PlayableTrack[]): void {
        this.currentPlaylist.set(null);
        this.queueService.setQueue(tracks, this.currentTrack());
    }

    public playPlaylist(playlist: PlaylistContext, tracks: PlayableTrack[], track?: PlayableTrack): void {
        if (!tracks.length) {
            return;
        }

        const first = track ?? (this.shuffle()
            ? tracks[Math.floor(Math.random() * tracks.length)]
            : tracks[0]);

        this.queueService.setQueue(tracks, this.currentTrack());
        this.currentPlaylist.set({
            id: playlist.id,
            permalinkUrl: playlist.permalinkUrl,
        });

        if (!first) {
            return;
        }

        if (!track && this.currentTrack()?.id === first.id) {
            if (this.loadingTrackId() !== first.id) {
                this.seek(0);
                if (!this.isPlaying()) {
                    this.togglePlay();
                }
            }
            return;
        }

        this.play(first);
    }

    public removeFromQueue(ids: number[]): void {
        this.queueService.removeFromQueue(ids);
        const current = this.currentTrack();
        if (current && ids.includes(current.id)) {
            this.playbackGeneration++;
            this.audioEngine.stop();
            this.currentTrack.set(null);
            this.loadingTrackId.set(null);
        }
    }

    public async play(track: PlayableTrack): Promise<void> {
        if (this.currentTrack()?.id === track.id) {
            if (this.loadingTrackId() === track.id) {
                return;
            }
            this.togglePlay();
            return;
        }

        const generation = ++this.playbackGeneration;
        this.audioEngine.stop();
        this.currentTrack.set(track);
        this.loadingTrackId.set(track.id);

        this.queueService.onTrackSelected(track);

        const streamUrl = track.streamUrl ?? this.buildStreamUrl(track);
        this.playSource(track, streamUrl, generation);
    }

    public togglePlay(): void {
        if (this.isPlaying()) {
            this.audioEngine.pause();
        } else if (this.audio.src) {
            this.audioEngine.audio.play().catch(() => { });
        }
    }

    public isTrackPlaying(trackId: number): boolean;
    public isTrackPlaying(): boolean;
    public isTrackPlaying(trackId?: number): boolean {
        const current = this.currentTrack();
        if (trackId !== undefined) {
            return this.isPlaying() && current?.id === trackId && this.loadingTrackId() !== trackId;
        }
        return this.isPlaying() && this.loadingTrackId() === null;
    }

    public seek(time: number): void {
        this.audioEngine.seek(time);
    }

    public next(): void {
        const nextTrack = this.queueService.getNextTrack(this.currentTrack());
        if (nextTrack) {
            this.play(nextTrack);
        }
    }

    public previous(): void {
        const current = this.currentTrack();
        if (!current) return;

        if (this.audio.currentTime > 3) {
            this.seek(0);
            return;
        }

        const prevTrack = this.queueService.getPreviousTrack(current);
        if (prevTrack) {
            this.play(prevTrack);
        }
    }
}
