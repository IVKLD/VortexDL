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

    let url: URL;
    try {
        url = new URL(candidate);
    } catch {
        return null;
    }

    const host = url.hostname.toLowerCase();
    if (host === 'soundcloud.com' || host.endsWith('.soundcloud.com')) {
        return /\/sets\//i.test(url.pathname) ? url.toString() : null;
    }

    if (host === 'youtube.com' || host.endsWith('.youtube.com') || host === 'youtu.be') {
        return url.searchParams.has('list') ? url.toString() : null;
    }

    return null;
}
