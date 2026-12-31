import { NotificationService } from '@app/services/notifications/notification.service';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { TrackRestriction } from '@shared/models/track-restriction.enum';
import { trackRestrictionTooltip } from '@shared/utils/track-restriction-tooltip.util';

export function notifyTrackRestriction(
    notification: NotificationService,
    track: Pick<PlayableTrack, 'artist' | 'title'>,
    restriction: TrackRestriction
) {
    notification.error(
        `Cannot play "${track.artist} – ${track.title}": ${trackRestrictionTooltip(restriction)}`
    );
}
