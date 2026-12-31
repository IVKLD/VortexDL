const SUPPORTED_PROXY_PROTOCOLS = ['http:', 'https:', 'socks5:', 'socks5h:'];

export function parseProxyUrl(value: string): URL | null {
    const trimmed = value.trim();

    if (!trimmed) {
        return null;
    }

    try {
        const url = new URL(trimmed);

        if (!SUPPORTED_PROXY_PROTOCOLS.includes(url.protocol) || !url.hostname) {
            return null;
        }

        return url;
    } catch {
        return null;
    }
}
