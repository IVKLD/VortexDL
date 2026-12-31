import { TrackRestriction } from '@shared/models/track-restriction.type';

export function trackRestrictionIcon(restriction: TrackRestriction): string {
    return restriction === 'drm' ? 'block' : 'lock';
}
