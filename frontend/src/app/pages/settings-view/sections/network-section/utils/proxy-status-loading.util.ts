import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';

export const proxyStatusLoading = (url: string): ProxyStatus => ({
    url,
    loading: true,
});
