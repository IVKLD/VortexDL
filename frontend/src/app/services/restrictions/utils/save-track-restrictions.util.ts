import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { TRACK_RESTRICTIONS_STORAGE_KEY } from '@app/services/restrictions/constants/track-restrictions-storage-key.constant';

export function saveTrackRestrictions(restrictions: ReadonlyMap<number, TrackRestriction>) {
    try {
        localStorage.setItem(TRACK_RESTRICTIONS_STORAGE_KEY, JSON.stringify(Object.fromEntries(restrictions)));
    } catch {
        // Ignore localStorage errors
    }
}
