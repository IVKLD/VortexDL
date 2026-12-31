export function mergeSyncingSnapshot(
    urls: string[],
    overlay: Map<string, boolean>
): string[] {
    const merged = urls.filter((url) => overlay.get(url) !== false);

    for (const [url, syncing] of overlay) {
        if (syncing && !merged.includes(url)) merged.push(url);
    }

    return merged;
}
