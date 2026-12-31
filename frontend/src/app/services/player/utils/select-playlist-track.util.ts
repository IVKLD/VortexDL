import { PlayableTrack } from '@shared/models/playable-track.type';

export function selectPlaylistTrack(
    track: PlayableTrack | undefined,
    playable: PlayableTrack[],
    shuffle: boolean,
): PlayableTrack | undefined {
    if (track) return track;
    if (shuffle) return playable[Math.floor(Math.random() * playable.length)];
    return playable[0];
}
