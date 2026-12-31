import { computed, inject, Injectable, NgZone, signal } from '@angular/core';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { PlaylistContext } from './player/models/playlist-context.type';
import { buildTrackStreamUrl } from './player/utils/build-track-stream-url.util';
import { errorName } from './player/utils/error-name.util';
import { handleTrackSourcePlayback } from './player/utils/handle-track-source-playback.util';
import { initPlayerSession } from './player/utils/init-player-session.util';
import { isTrackPlayingState } from './player/utils/is-track-playing.util';
import { resolvePlaybackDuration } from './player/utils/resolve-playback-duration.util';
import { resolvePlaybackFailure } from './player/utils/resolve-playback-failure.util';
import { resolveSeekDuration } from './player/utils/resolve-seek-duration.util';
import { selectPlaylistTrack } from './player/utils/select-playlist-track.util';
import { NotificationService } from './notification.service';
import { TrackRestrictionService } from './track-restriction.service';
import { AudioEngineService } from './player/audio-engine.service';
import { PlayerQueueService } from './player/player-queue.service';
import { PlayerStreamProbeService } from './player/stream-probe.service';
import { filterPlaylistPlayback } from './player/utils/filter-playlist-playback.util';
import { isTrackPlayable } from './player/utils/is-track-playable.util';

@Injectable({
    providedIn: 'root'
})
export class PlayerService {
    private readonly _notification = inject(NotificationService);
    private readonly zone = inject(NgZone);
    private readonly audioEngine = inject(AudioEngineService);
    private readonly queueService = inject(PlayerQueueService);
    private readonly streamProbe = inject(PlayerStreamProbeService);
    private readonly restrictions = inject(TrackRestrictionService);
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
    public readonly duration = computed(() =>
        resolvePlaybackDuration(this.currentTrack()?.duration, this.audioEngine.duration())
    );
    public readonly volume = this.audioEngine.volume;

    constructor() {
        this.setupAudioEngineCallbacks();
        initPlayerSession(this.zone, this.currentTrack, this.isPlaying, {
            togglePlay: () => this.togglePlay(),
            previous: () => this.previous(),
            next: () => this.next(),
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

    private stopPlayback(): void {
        this.audioEngine.stop();
        this.currentTrack.set(null);
        this.loadingTrackId.set(null);
    }

    private handlePlaybackError(track: PlayableTrack, error: unknown, prefix: string, generation: number): void {
        const name = errorName(error);
        const isCurrent = generation === this.playbackGeneration && this.currentTrack()?.id === track.id;
        if (!isCurrent || name === 'AbortError' || this.failedGeneration === generation) return;
        this.failedGeneration = generation;
        console.error(`${prefix} for "${track.artist} - ${track.title}" (id=${track.id}):`, error);

        if (name === 'NotAllowedError') {
            this.stopPlayback();
            this._notification.error(`${prefix}: ${parseErrorMessage(error, 'Unknown error')}`);
            return;
        }

        this.audioEngine.stop();
        this.loadingTrackId.set(null);
        void resolvePlaybackFailure(this.streamProbe, track, error).then((failure) => {
            if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) return;

            if (failure.drm) {
                this.skipDrmTrack(track, failure.detail, prefix);
                return;
            }

            this.stopPlayback();
            this._notification.error(`${prefix}: ${failure.detail}`);
        });
    }

    private skipDrmTrack(track: PlayableTrack, detail: string, prefix: string): void {
        this.restrictions.markDrm(track.id);
        const nextTrack = this.queueService.getNextTrack(track);

        if (!nextTrack) {
            this.stopPlayback();
            this._notification.error(`${prefix}: ${detail}`);
            return;
        }

        this.startTrack(nextTrack);
    }

    private playSource(track: PlayableTrack, src: string, generation: number): void {
        if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) return;
        this.sourceGeneration = generation;
        this.loadingTrackId.set(track.id);
        const isCurrent = () =>
            generation === this.playbackGeneration && this.currentTrack()?.id === track.id;
        handleTrackSourcePlayback(
            this.audioEngine.playSource(src),
            isCurrent,
            () => this.loadingTrackId.set(null),
            (err) => {
                if (errorName(err) !== 'AbortError') {
                    this.handlePlaybackError(track, err, 'Playback failed', generation);
                }
            },
        );
    }

    private startTrack(track: PlayableTrack): void {
        const generation = ++this.playbackGeneration;
        this.audioEngine.stop();
        this.currentTrack.set(track);
        this.loadingTrackId.set(track.id);
        this.queueService.onTrackSelected(track);
        this.playSource(track, buildTrackStreamUrl(track), generation);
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
        if (!tracks.length) return;
        const playable = filterPlaylistPlayback(this.restrictions, this._notification, tracks, track);
        if (!playable) return;
        const first = selectPlaylistTrack(track, playable, this.shuffle());
        this.queueService.setQueue(playable, this.currentTrack());
        this.currentPlaylist.set({ id: playlist.id, permalinkUrl: playlist.permalinkUrl });
        if (!first) return;

        if (!track && this.currentTrack()?.id === first.id) {
            if (this.loadingTrackId() !== first.id) {
                this.seek(0);
                if (!this.isPlaying()) this.togglePlay();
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
            this.stopPlayback();
        }
    }

    public async play(track: PlayableTrack): Promise<void> {
        if (!isTrackPlayable(this.restrictions, this._notification, track)) return;

        if (this.currentTrack()?.id === track.id) {
            if (this.loadingTrackId() === track.id) return;
            this.togglePlay();
            return;
        }

        this.startTrack(track);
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
        return isTrackPlayingState(this.isPlaying(), this.loadingTrackId(), this.currentTrack(), trackId);
    }

    public seek(time: number): void {
        this.audioEngine.seek(time);
    }

    public seekDuration(): number {
        return resolveSeekDuration(this.audio.duration, this.duration());
    }

    public next(): void {
        const nextTrack = this.queueService.getNextTrack(this.currentTrack());
        if (nextTrack) this.play(nextTrack);
    }

    public previous(): void {
        const current = this.currentTrack();
        if (!current) return;

        if (this.audio.currentTime > 3) {
            this.seek(0);
            return;
        }

        const prevTrack = this.queueService.getPreviousTrack(current);
        if (prevTrack) this.play(prevTrack);
    }
}
