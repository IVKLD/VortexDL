import { Injectable, signal } from '@angular/core';
import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { RestrictableTrack } from '@app/services/restrictions/models/restrictable-track.type';
import { loadTrackRestrictions } from '@app/services/restrictions/utils/load-track-restrictions.util';
import { saveTrackRestrictions } from '@app/services/restrictions/utils/save-track-restrictions.util';

@Injectable({ providedIn: 'root' })
export class TrackRestrictionService {
    private readonly _runtime = signal<ReadonlyMap<number, TrackRestriction>>(loadTrackRestrictions());

    private mark(trackId: number, restriction: TrackRestriction) {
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
        return tracks.filter((track) => !this.resolve(track));
    }

    public markDrm(trackId: number) {
        this.mark(trackId, TrackRestriction.Drm);
    }
}
