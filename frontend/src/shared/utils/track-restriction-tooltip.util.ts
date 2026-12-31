import { TrackRestriction } from '@shared/models/track-restriction.type';

export function trackRestrictionTooltip(restriction: TrackRestriction): string {
    return restriction === 'drm'
        ? 'DRM-protected — cannot be played'
        : 'Requires SoundCloud Go+ subscription';
}
