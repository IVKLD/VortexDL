import { type ProxyTestResultRdo } from '@app/pages/settings-view/models/proxy-test-result-rdo.type';
import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';

export const proxyStatusFromResult = (result: ProxyTestResultRdo): ProxyStatus => ({
    url: result.url,
    loading: false,
    valid: result.valid,
    error: result.error || undefined,
});
