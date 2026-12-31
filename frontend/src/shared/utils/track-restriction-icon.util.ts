import { TrackRestriction } from '@shared/models/track-restriction.enum';

export function trackRestrictionIcon(restriction: TrackRestriction): string {
    return restriction === TrackRestriction.Drm ? 'block' : 'lock';
}
