import { computed, inject, Injectable, NgZone, signal } from '@angular/core';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { PlaylistContext } from './models/playlist-context.type';
import { buildTrackStreamUrl } from './utils/build-track-stream-url.util';
import { errorName } from './utils/error-name.util';
import { handleTrackSourcePlayback } from './utils/handle-track-source-playback.util';
import { initPlayerSession } from './utils/init-player-session.util';
import { resolvePlaybackDuration } from './utils/resolve-playback-duration.util';
import { resolvePlaybackFailure } from './utils/resolve-playback-failure.util';
import { resolveSeekDuration } from './utils/resolve-seek-duration.util';
import { selectPlaylistTrack } from './utils/select-playlist-track.util';
import { NotificationService } from '../notifications/notification.service';
import { TrackRestrictionService } from '../restrictions/track-restriction.service';
import { AudioEngineService } from './audio-engine.service';
import { PlayerQueueService } from './player-queue.service';
import { PlayerStreamProbeService } from './stream-probe.service';
import { filterPlaylistPlayback } from './utils/filter-playlist-playback.util';
import { isTrackPlayable } from './utils/is-track-playable.util';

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
    public readonly playingTrackId = computed<number | null>(() => (!this.isPlaying() || this.loadingTrackId() !== null ? null : this.currentTrack()?.id ?? null));
    public readonly progress = this.audioEngine.progress;
    public readonly duration = computed(() => resolvePlaybackDuration(this.currentTrack()?.duration, this.audioEngine.duration()));
    public readonly volume = this.audioEngine.volume;

    constructor() {
        this.setupAudioEngineCallbacks();
        initPlayerSession(this.zone, this.currentTrack, this.isPlaying, {
            togglePlay: () => this.togglePlay(), previous: () => this.previous(), next: () => this.next(),
        });
    }

    private setupAudioEngineCallbacks() {
        this.audioEngine.onEnded = () => this.next();

        this.audioEngine.onError = (err) => {
            const current = this.currentTrack();
            if (current) this.handlePlaybackError(current, err, 'Audio playback failed', this.sourceGeneration);
        };
    }

    private stopPlayback() {
        this.audioEngine.stop();
        this.currentTrack.set(null);
        this.loadingTrackId.set(null);
    }

    private handlePlaybackError(track: PlayableTrack, error: unknown, prefix: string, generation: number) {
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
        resolvePlaybackFailure(this.streamProbe, track, error).then((failure) => {
            if (generation !== this.playbackGeneration || this.currentTrack()?.id !== track.id) return;

            if (failure.drm) {
                this.skipDrmTrack(track, failure.detail, prefix);
                return;
            }

            this.stopPlayback();
            this._notification.error(`${prefix}: ${failure.detail}`);
        });
    }

    private skipDrmTrack(track: PlayableTrack, detail: string, prefix: string) {
        this.restrictions.markDrm(track.id);
        const nextTrack = this.queueService.getNextTrack(track);

        if (!nextTrack) {
            this.stopPlayback();
            this._notification.error(`${prefix}: ${detail}`);
            return;
        }

        this.startTrack(nextTrack);
    }

    private playSource(track: PlayableTrack, src: string, generation: number) {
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

    private startTrack(track: PlayableTrack) {
        const generation = ++this.playbackGeneration;
        this.audioEngine.stop();
        this.currentTrack.set(track);
        this.loadingTrackId.set(track.id);
        this.queueService.onTrackSelected(track);
        this.playSource(track, buildTrackStreamUrl(track), generation);
    }

    public toggleShuffle() {
        this.queueService.toggleShuffle(this.currentTrack());
    }

    public setQueue(tracks: PlayableTrack[]) {
        this.currentPlaylist.set(null);
        this.queueService.setQueue(tracks, this.currentTrack());
    }

    public playPlaylist(playlist: PlaylistContext, tracks: PlayableTrack[], track?: PlayableTrack) {
        if (!tracks.length) return;
        const playable = filterPlaylistPlayback(this.restrictions, this._notification, tracks, track);
        if (!playable) return;
        const first = selectPlaylistTrack(track, playable, this.shuffle());
        this.queueService.setQueue(playable, this.currentTrack());
        this.currentPlaylist.set({ id: playlist.id, permalinkUrl: playlist.permalinkUrl });
        if (!first) return;

        if (!track && this.currentTrack()?.id === first.id) {
            if (this.loadingTrackId() !== first.id) {
                this.audioEngine.seek(0);
                if (!this.isPlaying()) this.togglePlay();
            }

            return;
        }

        this.play(first);
    }

    public removeFromQueue(ids: number[]) {
        const original = this.queue();
        const current = this.currentTrack();
        this.queueService.removeFromQueue(ids);
        if (!current || !ids.includes(current.id)) return;
        const remaining = new Set(this.queue().map((track) => track.id));
        const start = original.findIndex((track) => track.id === current.id);

        for (let step = 1; step <= original.length; step++) {
            const candidate = original[(start + step) % original.length];
            if (!candidate || !remaining.has(candidate.id)) continue;

            this.play(candidate);
            return;
        }

        this.playbackGeneration++;
        this.stopPlayback();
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

    public togglePlay() {
        if (this.isPlaying()) {
            this.audioEngine.pause();
            return;
        }

        if (!this.audioEngine.audio.src) return;
        const track = this.currentTrack();
        const generation = this.playbackGeneration;
        this.audioEngine.audio.play().catch((error) => {
            if (!track) {
                this._notification.error(parseErrorMessage(error, 'Playback failed'));
                return;
            }

            this.handlePlaybackError(track, error, 'Playback failed', generation);
        });
    }

    public setVolume(value: number) {
        this.audioEngine.setVolume(value);
    }

    public toggleMute() {
        this.audioEngine.toggleMute();
    }

    public seek(time: number) {
        this.audioEngine.seek(time);
    }

    public seekDuration(): number {
        return resolveSeekDuration(this.audioEngine.audio.duration, this.duration());
    }

    public next() {
        const nextTrack = this.queueService.getNextTrack(this.currentTrack());
        if (nextTrack) this.play(nextTrack);
    }

    public previous() {
        const current = this.currentTrack();
        if (!current) return;

        if (this.audioEngine.audio.currentTime > 3) {
            this.audioEngine.seek(0);
            return;
        }

        const prevTrack = this.queueService.getPreviousTrack(current);
        if (prevTrack) this.play(prevTrack);
    }
}
