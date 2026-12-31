import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { NotificationService } from '@app/services/notification.service';
import { WebSocketService } from '@app/services/websocket.service';
import { Observable, tap } from 'rxjs';
import { UserSettingsRdo } from '@app/pages/settings-view/models/user-settings-rdo.type';
import { UserSettingsDto } from '@app/pages/settings-view/models/user-settings-dto.type';
import { ProxyTestResultRdo } from '@app/pages/settings-view/models/proxy-test-result-rdo.type';
import { withNotification } from '@shared/utils/with-notification.util';
import { StorageInfo } from '@app/pages/settings-view/models/storage-info.type';
import { SyncAction } from '@app/pages/settings-view/models/sync-action.enum';
import { SyncProviderPayload } from '@app/pages/settings-view/models/sync-provider-payload.type';

@Injectable({ providedIn: 'root' })
export class SettingsService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public getSettings() {
        return this._http.get<UserSettingsRdo>('/settings');
    }

    public updateSettings(userSettings: UserSettingsDto) {
        return this._http.post('/settings', userSettings).pipe(
            withNotification(this._notification, null, 'Failed to update settings')
        );
    }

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


    public syncBackup(action: SyncAction, provider: SyncProviderPayload) {
        const actionLabel = action === SyncAction.Export ? 'exported' : 'imported';
        const failActionLabel = action === SyncAction.Export ? 'export' : 'import';

        return this._http.post('/settings/sync', {
            action,
            provider,
        }).pipe(
            withNotification(
                this._notification,
                `Configuration snapshot ${actionLabel} successfully`,
                `Failed to ${failActionLabel} backup`
            )
        );
    }
}

@Injectable({ providedIn: 'root' })
export class SettingsTestingService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);
    private readonly _ws = inject(WebSocketService);

    public testSoundCloud(url: string) {
        return this._http.post<string>('/settings/test/soundcloud', { url }).pipe(
            withNotification(this._notification, 'SoundCloud URL is valid', 'Invalid configuration')
        );
    }

    public testSingleProxy(proxyUrl: string): Observable<ProxyTestResultRdo> {
        return this.testProxy([proxyUrl]).pipe(
            tap((res) => {
                if (res.valid) {
                    this._notification.success('Proxy connection successful');
                } else {
                    const err = res.error || 'Proxy is not able to reach SoundCloud API';
                    this._notification.error(err);
                }
            }),
            withNotification(this._notification, null, 'Proxy verification failed')
        );
    }

    public testProxy(proxyUrls: string[]): Observable<ProxyTestResultRdo> {
        return this._ws.requestStream('/api/settings/test/proxy/ws', proxyUrls, proxyUrls.length);
    }
}