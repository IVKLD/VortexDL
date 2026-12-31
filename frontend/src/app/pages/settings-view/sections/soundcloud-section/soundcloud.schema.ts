import { max, min, pattern, required, schema } from '@angular/forms/signals';
import { SoundcloudSettings } from '@app/pages/settings-view/models/soundcloud-settings.type';
import { SOUNDCLOUD_PROFILE_URL_PATTERN } from '@shared/constants/soundcloud-profile-url-pattern.constant';

export const soundcloudSchema = schema<SoundcloudSettings>((f) => {
    pattern(f.profileUrl, SOUNDCLOUD_PROFILE_URL_PATTERN, { message: 'Invalid SoundCloud URL' });

    required(f.syncInterval, { message: 'Sync interval is required' });
    min(f.syncInterval, 1, { message: 'Interval must be at least 1 minute' });
    max(f.syncInterval, 1440, { message: 'Interval cannot exceed 24 hours' });
});
