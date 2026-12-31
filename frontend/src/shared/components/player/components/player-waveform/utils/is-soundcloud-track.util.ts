import { PlayableTrack } from '@shared/models/playable-track.type';

export function isSoundCloudTrack(track: PlayableTrack): boolean {
    const url = track.permalinkUrl ?? track.sourceUrl;
    return !!url && /soundcloud\.(?:com|cloud)/i.test(url);
}
