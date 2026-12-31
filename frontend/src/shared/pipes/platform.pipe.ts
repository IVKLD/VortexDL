import { Pipe, PipeTransform } from '@angular/core';
import { SupportedPlatform } from '@shared/models/supported-platform.enum';
import { isSoundCloudHost } from '@shared/utils/is-soundcloud-host.util';
import { isYouTubeHost } from '@shared/utils/is-youtube-host.util';
import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

@Pipe({
    name: 'platform',
})
export class PlatformPipe implements PipeTransform {
    transform(input?: string): SupportedPlatform | false {
        if (!input) {
            return false;
        }

        const url = parseHttpUrl(input);

        if (!url) {
            return false;
        }

        if (isYouTubeHost(url.hostname)) {
            return SupportedPlatform.YouTube;
        }

        if (isSoundCloudHost(url.hostname)) {
            return SupportedPlatform.SoundCloud;
        }

        return false;
    }
}
