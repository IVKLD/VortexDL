export function isSameTrackId(
    left: number | null | undefined,
    right: number | null | undefined,
): boolean {
    return left !== null && left !== undefined && left === right;
}
