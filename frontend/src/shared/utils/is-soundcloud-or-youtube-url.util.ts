import { isSoundCloudUrl } from '@shared/utils/is-soundcloud-url.util';
import { isYouTubeUrl } from '@shared/utils/is-youtube-url.util';

export const isSoundCloudOrYouTubeUrl = (value: string): boolean =>
    isSoundCloudUrl(value) || isYouTubeUrl(value);
