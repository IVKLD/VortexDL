import { SchemaPath } from '@angular/forms/signals';
import { isSoundCloudOrYouTubeUrl } from '@shared/utils/is-soundcloud-or-youtube-url.util';
import { validateUrlFormat } from '@shared/utils/validate-url-format.util';

export const downloadUrl = (path: SchemaPath<string>) => {
    validateUrlFormat(path, isSoundCloudOrYouTubeUrl, 'downloadUrl', 'Invalid SoundCloud or YouTube URL');
};
