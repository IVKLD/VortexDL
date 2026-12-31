import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { StorageInfo } from '@app/pages/settings-view/models/storage-info.type';

@Injectable()
export class AdbService {
    private readonly _http = inject(HttpClient);

    public getAdbDevices() {
        return this._http.get<string[]>('/devices');
    }

    public getDeviceStorages(deviceId: string) {
        return this._http.get<StorageInfo[]>(`/devices/${deviceId}/storage`);
    }

    public pullFromDevice(deviceId: string, mirror: boolean) {
        return this._http.post<{ pulled: number; deleted: number; failed: number }>(
            `/devices/${deviceId}/pull`,
            { mirror }
        );
    }
}
