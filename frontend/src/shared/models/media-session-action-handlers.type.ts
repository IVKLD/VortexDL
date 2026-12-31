export interface MediaSessionActionHandlers {
    onPlay?: () => void;
    onPause?: () => void;
    onPreviousTrack?: () => void;
    onNextTrack?: () => void;
}
