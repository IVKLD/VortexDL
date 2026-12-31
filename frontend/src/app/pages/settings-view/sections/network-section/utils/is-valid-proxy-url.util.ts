import { parseProxyUrl } from '@app/pages/settings-view/sections/network-section/utils/parse-proxy-url.util';

export function isValidProxyUrl(value: string): boolean {
    return parseProxyUrl(value) !== null;
}
