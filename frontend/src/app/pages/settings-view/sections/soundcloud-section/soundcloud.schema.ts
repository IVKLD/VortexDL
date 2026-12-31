import { max, min, required, schema } from '@angular/forms/signals';
import { soundCloudUrl } from '@app/pages/settings-view/sections/soundcloud-section/utils/soundcloud-url.util';
import { SoundcloudSettings } from '@app/pages/settings-view/models/soundcloud-settings.type';

export const soundcloudSchema = schema<SoundcloudSettings>((f) => {
    soundCloudUrl(f.profileUrl);

    required(f.syncInterval, { message: 'Sync interval is required' });
    min(f.syncInterval, 1, { message: 'Interval must be at least 1 minute' });
    max(f.syncInterval, 1440, { message: 'Interval cannot exceed 24 hours' });
});
