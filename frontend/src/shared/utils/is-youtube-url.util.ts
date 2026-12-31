import { isYouTubeHost } from '@shared/utils/is-youtube-host.util';
import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

export const isYouTubeUrl = (value: string): boolean => {
    const url = parseHttpUrl(value);
    return url !== null && isYouTubeHost(url.hostname) && url.pathname.length > 1;
};
