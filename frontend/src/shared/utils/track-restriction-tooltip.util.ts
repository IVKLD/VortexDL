import { TrackRestriction } from '@shared/models/track-restriction.enum';

export function trackRestrictionTooltip(restriction: TrackRestriction | null | undefined): string {
    if (!restriction) {
        return '';
    }

    return restriction === TrackRestriction.Drm
        ? 'DRM-protected — cannot be played'
        : 'Requires SoundCloud Go+ subscription';
}
