import { computed, inject, Injectable, NgZone } from '@angular/core';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { PlaylistContext } from './models/playlist-context.type';
import { initPlayerSession } from './utils/init-player-session.util';
import { resolvePlaybackDuration } from './utils/resolve-playback-duration.util';
import { NotificationService } from '../notifications/notification.service';
import { TrackRestrictionService } from '../restrictions/track-restriction.service';
import { AudioEngineService } from './audio-engine.service';
import { PlayerQueueService } from './player-queue.service';
import { PlayerPlaybackService } from './player-playback.service';
import { isTrackPlayable } from './utils/is-track-playable.util';

@Injectable({
    providedIn: 'root'
})
export class PlayerService {
    private readonly _notification = inject(NotificationService);
    private readonly zone = inject(NgZone);
    private readonly audioEngine = inject(AudioEngineService);
    private readonly queueService = inject(PlayerQueueService);
    private readonly restrictions = inject(TrackRestrictionService);
    private readonly _playback = inject(PlayerPlaybackService);

    public readonly currentTrack = this._playback.currentTrack;
    public readonly currentPlaylist = this._playback.currentPlaylist;
    public readonly loadingTrackId = this._playback.loadingTrackId;
    public readonly queue = this.queueService.queue;
    public readonly shuffle = this.queueService.shuffle;
    public readonly isPlaying = this.audioEngine.isPlaying;
    public readonly playingTrackId = computed<number | null>(() => (!this.isPlaying() || this.loadingTrackId() !== null ? null : this.currentTrack()?.id ?? null));
    public readonly progress = this.audioEngine.progress;
    public readonly duration = computed(() => resolvePlaybackDuration(this.currentTrack()?.duration, this.audioEngine.duration()));
    public readonly volume = this.audioEngine.volume;

    constructor() {
        this.audioEngine.onEnded = () => this.next();
        initPlayerSession(this.zone, this.currentTrack, this.isPlaying, {
            togglePlay: () => this.togglePlay(), previous: () => this.previous(), next: () => this.next(),
        });
    }

    public toggleShuffle() { this.queueService.toggleShuffle(); }

    public setQueue(tracks: PlayableTrack[]) {
        this._playback.currentPlaylist.set(null);
        this.queueService.setQueue(tracks);
    }

    public playPlaylist(playlist: PlaylistContext, tracks: PlayableTrack[], track?: PlayableTrack): boolean {
        if (track && this.currentTrack()?.id === track.id) {
            if (this.loadingTrackId() !== track.id) this.togglePlay();
            return false;
        }

        if (track && !isTrackPlayable(this.restrictions, this._notification, track)) return false;
        const playable = this.restrictions.filterPlayable(tracks);

        if (!playable.length) {
            const restricted = tracks[0];
            if (restricted) isTrackPlayable(this.restrictions, this._notification, restricted);
            return false;
        }

        const first = track ?? (this.shuffle() ? playable[Math.floor(Math.random() * playable.length)] : playable[0]);
        if (!first) return false;
        this.queueService.setQueue(playable);

        if (!track && this.currentTrack()?.id === first.id) {
            if (this.loadingTrackId() === first.id) return false;
            this.audioEngine.seek(0);
            if (!this.isPlaying()) this.togglePlay();
            this._playback.currentPlaylist.set(playlist);
            return true;
        }

        this.play(first);
        if (this.currentTrack()?.id !== first.id) return false;
        this._playback.currentPlaylist.set(playlist);
        return true;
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

        this._playback.stop();
    }

    public play(track: PlayableTrack) {
        if (!isTrackPlayable(this.restrictions, this._notification, track)) return;

        if (this.currentTrack()?.id === track.id) {
            if (this.loadingTrackId() === track.id) return;
            this.togglePlay();
            return;
        }

        this._playback.start(track);
    }

    public togglePlay() { this._playback.toggle(); }

    public setVolume(value: number) { this.audioEngine.setVolume(value); }

    public toggleMute() { this.audioEngine.toggleMute(); }

    public seek(time: number) { this.audioEngine.seek(time); }

    public seekDuration(): number {
        const audioDuration = this.audioEngine.audio.duration;
        return Number.isFinite(audioDuration) && audioDuration > 0 ? audioDuration : this.duration();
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
