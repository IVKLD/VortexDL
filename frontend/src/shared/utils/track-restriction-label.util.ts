import { TrackRestriction } from '@shared/models/track-restriction.type';

export function trackRestrictionLabel(restriction: TrackRestriction): string {
    return restriction === 'drm' ? 'DRM' : 'Go+';
}
