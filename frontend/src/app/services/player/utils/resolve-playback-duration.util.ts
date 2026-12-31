export function resolvePlaybackDuration(
    trackMs: number | null | undefined,
    audioDuration: number,
): number {
    const metadataDuration = trackMs && trackMs > 0 ? trackMs / 1000 : 0;

    if (audioDuration <= 0) return metadataDuration;

    if (metadataDuration > 0 && Math.abs(audioDuration - metadataDuration) <= 0.5) {
        return metadataDuration;
    }

    return audioDuration;
}
