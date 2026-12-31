import { TrackRestriction } from '@shared/models/track-restriction.type';
import { TRACK_RESTRICTIONS_STORAGE_KEY } from '@app/services/utils/track-restrictions-storage-key.util';

export function saveTrackRestrictions(restrictions: ReadonlyMap<number, TrackRestriction>): void {
    try {
        const record: Record<number, TrackRestriction> = {};

        for (const [id, restriction] of restrictions) {
            record[id] = restriction;
        }

        localStorage.setItem(TRACK_RESTRICTIONS_STORAGE_KEY, JSON.stringify(record));
    } catch {
        // Ignore localStorage errors
    }
}
