import { pattern, schema } from '@angular/forms/signals';
import { NetworkSettings } from '@app/pages/settings-view/models/network-settings.type';
import { PROXY_URL_PATTERN } from '@shared/constants/proxy-url-pattern.constant';

export const networkSchema = schema<NetworkSettings>((f) => pattern(f.proxyUrl, PROXY_URL_PATTERN, { message: 'Invalid proxy URL (e.g. socks5://127.0.0.1:1080)' }));
