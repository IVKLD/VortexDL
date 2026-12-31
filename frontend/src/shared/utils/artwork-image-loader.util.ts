import { ImageLoaderConfig } from '@angular/common';
import { SOUNDCLOUD_ARTWORK_SIZES } from '@shared/constants/soundcloud-artwork-sizes.constant';

const SOUNDCLOUD_ARTWORK_SIZE_PATTERN = /^(.*)-t\d+x\d+(\.[a-z0-9]+)(\?.*)?$/i;

export const artworkImageLoader = (config: ImageLoaderConfig): string => {
    const width = config.width;
    if (!width || width <= 0) return config.src;
    const match = config.src.match(SOUNDCLOUD_ARTWORK_SIZE_PATTERN);
    if (!match) return config.src;
    const [, base, extension, query = ''] = match;
    const size = SOUNDCLOUD_ARTWORK_SIZES.find((s) => s >= width) ?? SOUNDCLOUD_ARTWORK_SIZES[SOUNDCLOUD_ARTWORK_SIZES.length - 1];
    return `${base}-t${size}x${size}${extension}${query}`;
};
