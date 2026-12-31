export function dialAriaValue(progress: number, duration: number): number {
    if (duration <= 0) return 0;
    return Math.round(Math.max(0, Math.min(1, progress / duration)) * 100);
}
