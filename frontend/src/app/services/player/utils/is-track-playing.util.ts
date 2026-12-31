import { PlayableTrack } from '@shared/models/playable-track.type';

export function isTrackPlayingState(
    isPlaying: boolean,
    loadingTrackId: number | null,
    currentTrack: PlayableTrack | null,
    trackId?: number,
): boolean {
    if (trackId !== undefined) {
        return isPlaying && currentTrack?.id === trackId && loadingTrackId !== trackId;
    }

    return isPlaying && loadingTrackId === null;
}
