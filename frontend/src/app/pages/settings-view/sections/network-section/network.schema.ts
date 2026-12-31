import { schema, validate } from '@angular/forms/signals';
import { NetworkSettings } from '@app/pages/settings-view/models/network-settings.type';
import { isValidProxyUrl } from '@app/pages/settings-view/sections/network-section/utils/is-valid-proxy-url.util';

export const networkSchema = schema<NetworkSettings>((f) => {
    validate(f.proxyUrl, (ctx) => {
        const val = ctx.value();

        if (val && !isValidProxyUrl(val)) {
            return { kind: 'pattern', message: 'Invalid proxy URL (e.g. socks5://127.0.0.1:1080)' };
        }

        return null;
    });
});
