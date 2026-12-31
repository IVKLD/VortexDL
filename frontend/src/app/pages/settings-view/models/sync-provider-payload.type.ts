import { LocalProviderPayload } from '@app/pages/settings-view/models/local-provider-payload.type';
import { UrlProviderPayload } from '@app/pages/settings-view/models/url-provider-payload.type';
import { WebDavPayload } from '@app/pages/settings-view/models/webdav-payload.type';

export type SyncProviderPayload =
    | { webDav: WebDavPayload }
    | { local: LocalProviderPayload }
    | { url: UrlProviderPayload };
