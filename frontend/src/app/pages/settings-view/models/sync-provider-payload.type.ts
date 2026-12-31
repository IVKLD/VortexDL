import { LocalProviderPayload } from '@app/pages/settings-view/models/local-provider-payload.type';
import { UrlProviderPayload } from '@app/pages/settings-view/models/url-provider-payload.type';
import { WebDavProviderPayload } from '@app/pages/settings-view/models/webdav-provider-payload.type';

export type SyncProviderPayload =
    | { webDav: WebDavProviderPayload }
    | { local: LocalProviderPayload }
    | { url: UrlProviderPayload };
