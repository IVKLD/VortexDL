import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';

export const proxyStatusError = (url: string, error: string): ProxyStatus => ({
    url,
    loading: false,
    valid: false,
    error,
});
