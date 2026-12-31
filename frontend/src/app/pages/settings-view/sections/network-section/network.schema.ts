import { pattern, schema } from '@angular/forms/signals';
import { NetworkSettings } from '@app/pages/settings-view/models/network-settings.type';

export const networkSchema = schema<NetworkSettings>((f) => pattern(f.proxyUrl, /^\s*(?:https?|socks5h?):\/\/[^/\s?#]+(?:[/?#]\S*)?\s*$/i, { message: 'Invalid proxy URL (e.g. socks5://127.0.0.1:1080)' }));
