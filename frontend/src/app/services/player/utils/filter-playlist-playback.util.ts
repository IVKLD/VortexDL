import { NotificationService } from '@app/services/notifications/notification.service';
import { TrackRestrictionService } from '@app/services/restrictions/track-restriction.service';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { isTrackPlayable } from './is-track-playable.util';

export function filterPlaylistPlayback(
    restrictions: TrackRestrictionService,
    notification: NotificationService,
    tracks: PlayableTrack[],
    track?: PlayableTrack
): PlayableTrack[] | null {
    if (track && !isTrackPlayable(restrictions, notification, track)) return null;
    const playable = restrictions.filterPlayable(tracks);
    if (playable.length) return playable;
    const restricted = tracks[0];
    if (restricted) isTrackPlayable(restrictions, notification, restricted);
    return null;
}
