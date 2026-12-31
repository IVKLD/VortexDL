import { MediaSessionActionHandlers } from '@shared/models/media-session-action-handlers.type';

export const setupMediaSessionHandlers = (handlers: MediaSessionActionHandlers): void => {
    if (!('mediaSession' in navigator)) return;

    if (handlers.onPlay) {
        navigator.mediaSession.setActionHandler('play', handlers.onPlay);
    }

    if (handlers.onPause) {
        navigator.mediaSession.setActionHandler('pause', handlers.onPause);
    }

    if (handlers.onPreviousTrack) {
        navigator.mediaSession.setActionHandler('previoustrack', handlers.onPreviousTrack);
    }

    if (handlers.onNextTrack) {
        navigator.mediaSession.setActionHandler('nexttrack', handlers.onNextTrack);
    }
};
