import { AdbDeviceSettings } from '@app/pages/settings-view/models/adb-device-settings.type';

export type AdbSettings = {
    autoSync: boolean;
    devices: AdbDeviceSettings[];
};
