import { isSoundCloudHost } from '@shared/utils/is-soundcloud-host.util';
import { isYouTubeHost } from '@shared/utils/is-youtube-host.util';
import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

const KNOWN_HOST_PREFIX = /^(?:(?:www|m)\.)?(?:soundcloud\.com|on\.soundcloud\.com|youtube\.com|youtu\.be)\//i;

/**
 * Returns a normalized URL when the input points to a SoundCloud or YouTube playlist,
 * otherwise null. Supports pasted links without the scheme.
 */
export function playlistUrlFromInput(input: string): string | null {
    let candidate = input.trim();

    if (!candidate) {
        return null;
    }

    if (!/^https?:\/\//i.test(candidate)) {
        if (!KNOWN_HOST_PREFIX.test(candidate)) {
            return null;
        }

        candidate = `https://${candidate}`;
    }

    const url = parseHttpUrl(candidate);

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
