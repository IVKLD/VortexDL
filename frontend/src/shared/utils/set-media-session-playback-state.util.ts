export const setMediaSessionPlaybackState = (playing: boolean): void => {
    if ('mediaSession' in navigator) {
        navigator.mediaSession.playbackState = playing ? 'playing' : 'paused';
    }
};
