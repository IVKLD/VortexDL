import { TrackRestriction } from '@shared/models/track-restriction.enum';

export function trackRestrictionLabel(restriction: TrackRestriction): string {
    return restriction === TrackRestriction.Drm ? 'DRM' : 'Go+';
}
