import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { StorageInfo } from '@app/pages/settings-view/models/storage-info.type';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';

@Injectable()
export class AdbService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public getAdbDevices() {
        return this._http.get<string[]>('/devices').pipe(
            withNotification(this._notification, null, 'Failed to load ADB devices')
        );
    }

    public getDeviceStorages(deviceId: string) {
        return this._http.get<StorageInfo[]>(`/devices/${deviceId}/storage`).pipe(
            withNotification(this._notification, null, 'Failed to load device storage')
        );
    }

    public pullFromDevice(deviceId: string, mirror: boolean) {
        return this._http.post<{ pulled: number; deleted: number; failed: number }>(
            `/devices/${deviceId}/pull`,
            { mirror }
        ).pipe(
            withNotification(this._notification, null, `Failed to import from ${deviceId}`)
        );
    }
}
