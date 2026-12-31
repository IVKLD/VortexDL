export function appendUnique<T extends { id: string | number }>(prev: T[], next: T[]): T[] {
    const ids = new Set(prev.map((item) => item.id));
    return [...prev, ...next.filter((item) => !ids.has(item.id))];
}
