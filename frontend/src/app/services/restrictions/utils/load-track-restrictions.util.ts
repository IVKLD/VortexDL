import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { TRACK_RESTRICTIONS_STORAGE_KEY } from '@app/services/restrictions/constants/track-restrictions-storage-key.constant';

export function loadTrackRestrictions(): Map<number, TrackRestriction> {
    try {
        const raw = localStorage.getItem(TRACK_RESTRICTIONS_STORAGE_KEY);
        if (!raw) return new Map();
        const parsed: unknown = JSON.parse(raw);
        if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return new Map();
        const restrictions = new Map<number, TrackRestriction>();

        for (const [id, value] of Object.entries(parsed as Record<string, unknown>)) {
            const trackId = Number(id);
            if (!Number.isFinite(trackId)) continue;
            if (value !== TrackRestriction.Drm && value !== TrackRestriction.GoPlus) continue;
            restrictions.set(trackId, value);
        }

        return restrictions;
    } catch {
        return new Map();
    }
}
