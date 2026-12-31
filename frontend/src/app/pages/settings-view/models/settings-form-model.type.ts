import { AdbSettings } from '@app/pages/settings-view/models/adb-settings.type';
import { DownloadSettings } from '@app/pages/settings-view/models/download-settings.type';
import { LibrarySyncSettings } from '@app/pages/settings-view/models/library-sync-settings.type';
import { NetworkSettings } from '@app/pages/settings-view/models/network-settings.type';
import { SoundcloudSettings } from '@app/pages/settings-view/models/soundcloud-settings.type';
import { SystemSettings } from '@app/pages/settings-view/models/system-settings.type';
import { WebDavSettings } from '@app/pages/settings-view/models/webdav-settings.type';

export type SettingsFormModel = {
    soundcloud: SoundcloudSettings;
    downloads: DownloadSettings;
    system: SystemSettings;
    network: NetworkSettings;
    adb: AdbSettings;
    webdav: WebDavSettings;
    librarySync: LibrarySyncSettings;
};
