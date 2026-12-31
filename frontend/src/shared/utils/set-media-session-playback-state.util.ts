export const setMediaSessionPlaybackState = (playing: boolean) => {
    if ('mediaSession' in navigator) navigator.mediaSession.playbackState = playing ? 'playing' : 'paused';
};
