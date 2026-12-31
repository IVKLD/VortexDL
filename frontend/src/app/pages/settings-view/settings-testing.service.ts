import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { Observable, tap } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { WebSocketService } from '@shared/services/websocket.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';
import { ProxyTestResultRdo } from '@app/pages/settings-view/models/proxy-test-result-rdo.type';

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
