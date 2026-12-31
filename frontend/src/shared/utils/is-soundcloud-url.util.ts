import { isSoundCloudHost } from '@shared/utils/is-soundcloud-host.util';
import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

export const isSoundCloudUrl = (value: string): boolean => {
    const url = parseHttpUrl(value);
    return url !== null && isSoundCloudHost(url.hostname) && url.pathname.length > 1;
};
