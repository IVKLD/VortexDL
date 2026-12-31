import { PROXY_URL_PATTERN } from '@app/pages/settings-view/sections/network-section/utils/proxy-url-pattern.util';
import { splitProxyLines } from '@app/pages/settings-view/sections/network-section/utils/split-proxy-lines.util';

export const parseProxies = (text: string): string[] => {
    if (!text) return [];
    return Array.from(new Set(splitProxyLines(text).filter(l => PROXY_URL_PATTERN.test(l))));
};
