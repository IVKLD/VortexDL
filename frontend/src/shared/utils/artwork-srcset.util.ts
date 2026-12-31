const SOUNDCLOUD_ARTWORK_SIZE_PATTERN = /^(.*)-t\d+x\d+(\.[a-z0-9]+)(\?.*)?$/i;

export const artworkSrcset = (url: string | undefined | null, width: number): string | undefined => {
    if (!url || width <= 0) return undefined;
    if (!SOUNDCLOUD_ARTWORK_SIZE_PATTERN.test(url)) return undefined;
    return '1x, 2x';
};
