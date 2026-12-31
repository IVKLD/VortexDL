import { NotificationService } from '@app/services/notification.service';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { TrackRestriction } from '@shared/models/track-restriction.type';
import { trackRestrictionTooltip } from '@shared/utils/track-restriction-tooltip.util';

export function notifyTrackRestriction(
    notification: NotificationService,
    track: Pick<PlayableTrack, 'artist' | 'title'>,
    restriction: TrackRestriction
): void {
    notification.error(
        `Cannot play "${track.artist} – ${track.title}": ${trackRestrictionTooltip(restriction)}`
    );
}
