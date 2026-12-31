import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { TRACK_RESTRICTIONS_STORAGE_KEY } from '@app/services/constants/track-restrictions-storage-key.constant';

export function saveTrackRestrictions(restrictions: ReadonlyMap<number, TrackRestriction>) {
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
