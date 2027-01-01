import { inject, Injectable, signal } from '@angular/core';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { PlaylistContext } from './models/playlist-context.type';
import { buildTrackStreamUrl } from './utils/build-track-stream-url.util';
import { errorName } from './utils/error-name.util';
import { resolvePlaybackFailure } from './utils/resolve-playback-failure.util';
import { NotificationService } from '../notifications/notification.service';
import { TrackRestrictionService } from '../restrictions/track-restriction.service';
import { AudioEngineService } from './audio-engine.service';
import { PlayerQueueService } from './player-queue.service';
import { PlayerStreamProbeService } from './stream-probe.service';

@Injectable({
    providedIn: 'root'
})
export class PlayerPlaybackService {
    private readonly _notification = inject(NotificationService);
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

    constructor() {
        this.audioEngine.onError = (err) => {
            const current = this.currentTrack();
            if (current) this.handlePlaybackError(current, err, 'Audio playback failed', this.sourceGeneration);
        };
    }

    private isCurrent(track: PlayableTrack, generation: number): boolean {
        return generation === this.playbackGeneration && this.currentTrack()?.id === track.id;
    }

    private handlePlaybackError(track: PlayableTrack, error: unknown, prefix: string, generation: number) {
        const name = errorName(error);
        if (!this.isCurrent(track, generation) || name === 'AbortError' || this.failedGeneration === generation) return;
        this.failedGeneration = generation;
        console.error(`${prefix} for "${track.artist} - ${track.title}" (id=${track.id}):`, error);

        if (name === 'NotAllowedError') {
            this.stop();
            this._notification.error(`${prefix}: ${parseErrorMessage(error, 'Unknown error')}`);
            return;
        }

        this.audioEngine.stop();
        this.loadingTrackId.set(null);
        resolvePlaybackFailure(this.streamProbe, track, error).then((failure) => {
            if (!this.isCurrent(track, generation)) return;

            if (failure.drm) {
                this.skipDrmTrack(track, failure.detail, prefix);
                return;
            }

            this.stop();
            this._notification.error(`${prefix}: ${failure.detail}`);
        });
    }

    private skipDrmTrack(track: PlayableTrack, detail: string, prefix: string) {
        this.restrictions.markDrm(track.id);
        const nextTrack = this.queueService.getNextTrack(track);

        if (!nextTrack) {
            this.stop();
            this._notification.error(`${prefix}: ${detail}`);
            return;
        }

        this.start(nextTrack);
    }

    private playSource(track: PlayableTrack, src: string, generation: number) {
        if (!this.isCurrent(track, generation)) return;
        this.sourceGeneration = generation;
        this.loadingTrackId.set(track.id);
        this.audioEngine.playSource(src)
            .then(() => { if (this.isCurrent(track, generation)) this.loadingTrackId.set(null); })
            .catch((err) => {
                if (!this.isCurrent(track, generation)) return;
                this.loadingTrackId.set(null);
                if (errorName(err) !== 'AbortError') this.handlePlaybackError(track, err, 'Playback failed', generation);
            });
    }

    public toggle() {
        if (this.audioEngine.isPlaying()) {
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

    public stop() {
        this.playbackGeneration++;
        this.audioEngine.stop();
        this.currentTrack.set(null);
        this.currentPlaylist.set(null);
        this.loadingTrackId.set(null);
    }

    public start(track: PlayableTrack) {
        const generation = ++this.playbackGeneration;
        this.audioEngine.stop();
        this.currentTrack.set(track);
        this.loadingTrackId.set(track.id);
        this.playSource(track, buildTrackStreamUrl(track), generation);
    }
}
