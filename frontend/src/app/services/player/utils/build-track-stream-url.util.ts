import { PlayableTrack } from '@shared/models/playable-track.type';

export function buildTrackStreamUrl(track: PlayableTrack): string {
    if (track.streamUrl) {
        return track.streamUrl;
    }

    if (track.permalinkUrl) {
        return `/api/stream/${track.id}?url=${encodeURIComponent(track.permalinkUrl)}`;
    }

    return `/api/stream/${track.id}`;
}
