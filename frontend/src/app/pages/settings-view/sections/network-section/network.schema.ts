import { schema, validate } from '@angular/forms/signals';
import { NetworkSettings } from '../../models/settings-form.model';

const SUPPORTED_PROXY_PROTOCOLS = ['http:', 'https:', 'socks5:', 'socks5h:'];

function isValidProxyUrl(value: string): boolean {
    try {
        const url = new URL(value.trim());
        return SUPPORTED_PROXY_PROTOCOLS.includes(url.protocol) && url.hostname.length > 0;
    } catch {
        return false;
    }
}

export const networkSchema = schema<NetworkSettings>((f) => {
    validate(f.proxyUrl, (ctx) => {
        const val = ctx.value();
        if (val && !isValidProxyUrl(val)) {
            return { kind: 'pattern', message: 'Invalid proxy URL (e.g. socks5://127.0.0.1:1080)' };
        }
        return null;
    });
});
