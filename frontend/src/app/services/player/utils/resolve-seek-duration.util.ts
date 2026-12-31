export function resolveSeekDuration(audioDuration: number, metadataDuration: number): number {
    if (Number.isFinite(audioDuration) && audioDuration > 0) return audioDuration;
    return metadataDuration;
}
