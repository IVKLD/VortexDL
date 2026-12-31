import { PlayableTrack } from '@shared/models/playable-track.type';
import { isSoundCloudUrl } from '@shared/utils/is-soundcloud-url.util';

export function isSoundCloudTrack(track: PlayableTrack): boolean {
    const url = track.permalinkUrl ?? track.sourceUrl;
    return !!url && isSoundCloudUrl(url);
}
