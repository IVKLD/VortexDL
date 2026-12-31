import { isValidProxyUrl } from '@app/pages/settings-view/sections/network-section/utils/is-valid-proxy-url.util';

export const parseProxies = (lines: readonly string[]): string[] =>
    Array.from(new Set(lines.filter(isValidProxyUrl)));
