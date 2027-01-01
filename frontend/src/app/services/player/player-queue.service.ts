import { computed, inject, Injectable, signal } from '@angular/core';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { TrackRestrictionService } from '@app/services/restrictions/track-restriction.service';

@Injectable({
    providedIn: 'root'
})
export class PlayerQueueService {
    private readonly restrictions = inject(TrackRestrictionService);
    private readonly _queue = signal<PlayableTrack[]>([]);
    private readonly _shuffle = signal<boolean>(
        localStorage.getItem('player_shuffle') === 'true'
    );

    public readonly queue = computed(() =>
        this._queue().filter((track) => !this.restrictions.isRestricted(track))
    );
    public readonly shuffle = this._shuffle.asReadonly();

    private findTrack(currentTrack: PlayableTrack | null, direction: 1 | -1): PlayableTrack | null {
        const q = this.queue();
        if (q.length === 0 || !currentTrack) return null;

        if (this._shuffle()) {
            const candidates = q.filter((track) => track.id !== currentTrack.id);
            if (!candidates.length) return null;
            return candidates[Math.floor(Math.random() * candidates.length)] ?? null;
        }

        const currentIndex = q.findIndex((t) => t.id === currentTrack.id);

        for (let step = 1; step < q.length; step++) {
            const candidate = q[(currentIndex + direction * step + 2 * q.length) % q.length];
            if (candidate && candidate.id !== currentTrack.id) return candidate;
        }

        return null;
    }

    public setQueue(tracks: PlayableTrack[]) {
        this._queue.set(this.restrictions.filterPlayable(tracks));
    }

    public removeFromQueue(ids: number[]) {
        this._queue.update((q) => q.filter((t) => !ids.includes(t.id)));
    }

    public toggleShuffle() {
        const newVal = !this._shuffle();
        this._shuffle.set(newVal);
        localStorage.setItem('player_shuffle', newVal.toString());
    }

    public getNextTrack(currentTrack: PlayableTrack | null): PlayableTrack | null {
        return this.findTrack(currentTrack, 1);
    }

    public getPreviousTrack(currentTrack: PlayableTrack | null): PlayableTrack | null {
        return this.findTrack(currentTrack, -1);
    }
}
