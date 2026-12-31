import { NotificationService } from '@app/services/notification.service';
import { TrackRestrictionService } from '@app/services/track-restriction.service';
import { notifyTrackRestriction } from '@app/services/utils/notify-track-restriction.util';
import { PlayableTrack } from '@shared/models/playable-track.type';

export function isTrackPlayable(
    restrictions: TrackRestrictionService,
    notification: NotificationService,
    track: PlayableTrack
): boolean {
    const restriction = restrictions.resolve(track);
    if (!restriction) return true;
    notifyTrackRestriction(notification, track, restriction);
    return false;
}
