import { SchemaPath } from '@angular/forms/signals';
import { isSoundCloudUrl } from '@shared/utils/is-soundcloud-url.util';
import { validateUrlFormat } from '@shared/utils/validate-url-format.util';

export const soundCloudUrl = (path: SchemaPath<string>) => {
    validateUrlFormat(path, isSoundCloudUrl, 'soundcloudUrl', 'Invalid SoundCloud URL');
};
