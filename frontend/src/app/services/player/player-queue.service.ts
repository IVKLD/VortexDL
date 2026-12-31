import { computed, inject, Injectable, signal } from '@angular/core';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { shuffleArray } from '@shared/utils/shuffle-array.util';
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

    private shuffleQueue: PlayableTrack[] = [];
    private shuffleIndex = -1;

    public readonly queue = computed(() =>
        this._queue().filter((track) => !this.restrictions.isRestricted(track))
    );
    public readonly shuffle = this._shuffle.asReadonly();

    private findTrack(currentTrack: PlayableTrack | null, direction: 1 | -1): PlayableTrack | null {
        const q = this._queue();
        if (q.length === 0 || !currentTrack) return null;

        if (this._shuffle()) {
            if (this.shuffleQueue.length === 0) {
                this.generateShuffleQueue(currentTrack);
            }

            const length = this.shuffleQueue.length;

            for (let step = 1; step < length; step++) {
                const idx = (this.shuffleIndex + direction * step + 2 * length) % length;
                const candidate = this.shuffleQueue[idx];

                if (
                    candidate &&
                    candidate.id !== currentTrack.id &&
                    !this.restrictions.isRestricted(candidate)
                ) {
                    this.shuffleIndex = idx;
                    return candidate;
                }
            }

            return null;
        }

        const currentIndex = q.findIndex(t => t.id === currentTrack.id);

        for (let step = 1; step < q.length; step++) {
            const candidate = q[(currentIndex + direction * step + 2 * q.length) % q.length];

            if (
                candidate &&
                candidate.id !== currentTrack.id &&
                !this.restrictions.isRestricted(candidate)
            ) {
                return candidate;
            }
        }

        return null;
    }

    public setQueue(tracks: PlayableTrack[], currentTrack: PlayableTrack | null) {
        this._queue.set(this.restrictions.filterPlayable(tracks));

        if (this._shuffle()) {
            this.generateShuffleQueue(currentTrack);
        }
    }

    public removeFromQueue(ids: number[]) {
        this._queue.update(q => q.filter(t => !ids.includes(t.id)));

        if (!this._shuffle()) return;

        const current = this.shuffleQueue[this.shuffleIndex] ?? null;
        this.shuffleQueue = this.shuffleQueue.filter(t => !ids.includes(t.id));

        if (this.shuffleQueue.length === 0) {
            this.shuffleIndex = -1;
            return;
        }

        if (!current) {
            this.shuffleIndex = Math.min(this.shuffleIndex, this.shuffleQueue.length - 1);
            return;
        }

        this.shuffleIndex = this.shuffleQueue.findIndex(t => t.id === current.id);
    }

    public toggleShuffle(currentTrack: PlayableTrack | null): boolean {
        const newVal = !this._shuffle();
        this._shuffle.set(newVal);
        localStorage.setItem('player_shuffle', newVal.toString());

        if (newVal) {
            this.generateShuffleQueue(currentTrack);
        } else {
            this.shuffleQueue = [];
            this.shuffleIndex = -1;
        }

        return newVal;
    }

    public generateShuffleQueue(current: PlayableTrack | null) {
        const q = shuffleArray(this.restrictions.filterPlayable(this._queue()));
        this.shuffleQueue = q;
        this.shuffleIndex = current ? q.findIndex(t => t.id === current.id) : -1;
    }

    public onTrackSelected(track: PlayableTrack) {
        if (this._shuffle()) {
            const idx = this.shuffleQueue.findIndex(t => t.id === track.id);

            if (idx !== -1) {
                this.shuffleIndex = idx;
            } else {
                this.generateShuffleQueue(track);
            }
        }
    }

    public getNextTrack(currentTrack: PlayableTrack | null): PlayableTrack | null {
        return this.findTrack(currentTrack, 1);
    }

    public getPreviousTrack(currentTrack: PlayableTrack | null): PlayableTrack | null {
        return this.findTrack(currentTrack, -1);
    }
}
