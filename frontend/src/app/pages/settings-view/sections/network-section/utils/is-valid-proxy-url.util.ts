const SUPPORTED_PROXY_PROTOCOLS = ['http:', 'https:', 'socks5:', 'socks5h:'];

export function isValidProxyUrl(value: string): boolean {
    try {
        const url = new URL(value.trim());
        return SUPPORTED_PROXY_PROTOCOLS.includes(url.protocol) && url.hostname.length > 0;
    } catch {
        return false;
    }
}
