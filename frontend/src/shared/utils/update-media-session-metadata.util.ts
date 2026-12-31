import { PlayableTrack } from '@shared/models/playable-track.type';

export const updateMediaSessionMetadata = (track: PlayableTrack, album = 'VortexDL'): void => {
    if (!('mediaSession' in navigator)) return;

    navigator.mediaSession.metadata = new MediaMetadata({
        title: track.title,
        artist: track.artist,
        album,
        artwork: track.artworkUrl ? [{ src: track.artworkUrl }] : [],
    });
};
