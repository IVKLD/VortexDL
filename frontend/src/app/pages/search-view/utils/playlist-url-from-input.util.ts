import { isSoundCloudHost } from '@shared/utils/is-soundcloud-host.util';
import { isYouTubeHost } from '@shared/utils/is-youtube-host.util';
import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

const SCHEME_PATTERN = /^[a-z][a-z0-9+.-]*:/i;
const HTTP_SCHEME_PATTERN = /^https?:\/\//i;
const KNOWN_HOST_PATTERN =
    /^(?:(?:www|m)\.)?(?:soundcloud\.com|on\.soundcloud\.com|youtube\.com|youtu\.be)\//i;

/**
 * Returns a normalized URL when the input points to a SoundCloud or YouTube playlist,
 * otherwise null. Accepts full http(s) links and pasted SoundCloud/YouTube links
 * without the scheme (https:// is implied for those known hosts only).
 */
export function playlistUrlFromInput(input: string): string | null {
    const candidate = input.trim();

    if (!candidate) {
        return null;
    }

    const hasHttpScheme = HTTP_SCHEME_PATTERN.test(candidate);

    if (SCHEME_PATTERN.test(candidate) && !hasHttpScheme) {
        return null;
    }

    if (!hasHttpScheme && !KNOWN_HOST_PATTERN.test(candidate)) {
        return null;
    }

    const url = parseHttpUrl(hasHttpScheme ? candidate : `https://${candidate}`);

    if (!url) {
        return null;
    }

    if (isSoundCloudHost(url.hostname)) {
        return /\/sets\//i.test(url.pathname) ? url.toString() : null;
    }

    if (isYouTubeHost(url.hostname)) {
        return url.searchParams.has('list') ? url.toString() : null;
    }

    return null;
}
