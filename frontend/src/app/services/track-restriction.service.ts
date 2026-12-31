import { Injectable, signal } from '@angular/core';
import { TrackRestriction } from '@shared/models/track-restriction.type';
import { RestrictableTrack } from '@app/services/models/restrictable-track.type';
import { loadTrackRestrictions } from '@app/services/utils/load-track-restrictions.util';
import { saveTrackRestrictions } from '@app/services/utils/save-track-restrictions.util';

@Injectable({ providedIn: 'root' })
export class TrackRestrictionService {
    private readonly _runtime = signal<ReadonlyMap<number, TrackRestriction>>(loadTrackRestrictions());
    public readonly runtimeRestrictions = this._runtime.asReadonly();

    private mark(trackId: number, restriction: TrackRestriction): void {
        if (this._runtime().get(trackId) === restriction) return;
        const next = new Map(this._runtime());
        next.set(trackId, restriction);
        this._runtime.set(next);
        saveTrackRestrictions(next);
    }

    public resolve(track: RestrictableTrack): TrackRestriction | null {
        return this._runtime().get(track.id) ?? track.restriction ?? null;
    }

    public isRestricted(track: RestrictableTrack): boolean {
        return this.resolve(track) !== null;
    }

    public filterPlayable<T extends RestrictableTrack>(tracks: T[]): T[] {
        const runtime = this._runtime();
        return tracks.filter((track) => {
            const restriction = runtime.get(track.id) ?? track.restriction;
            return !restriction;
        });
    }

    public markDrm(trackId: number): void {
        this.mark(trackId, 'drm');
    }
}
