import { effect, NgZone, Signal } from '@angular/core';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { setMediaSessionPlaybackState } from '@shared/utils/set-media-session-playback-state.util';
import { setupMediaSessionHandlers } from '@shared/utils/setup-media-session-handlers.util';
import { updateMediaSessionMetadata } from '@shared/utils/update-media-session-metadata.util';
import { PlayerSessionActions } from '../models/player-session-actions.type';
import { registerPlayerShortcuts } from './register-player-shortcuts.util';

export function initPlayerSession(
    zone: NgZone,
    currentTrack: Signal<PlayableTrack | null>,
    isPlaying: Signal<boolean>,
    actions: PlayerSessionActions,
): void {
    registerPlayerShortcuts(zone, () => currentTrack() !== null, () => actions.togglePlay());
    effect(() => {
        const track = currentTrack();
        if (track) updateMediaSessionMetadata(track);
    });
    effect(() => setMediaSessionPlaybackState(isPlaying()));
    setupMediaSessionHandlers({
        onPlay: () => actions.togglePlay(),
        onPause: () => actions.togglePlay(),
        onPreviousTrack: () => actions.previous(),
        onNextTrack: () => actions.next(),
    });
}
