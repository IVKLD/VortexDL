import { HttpClient, HttpParams } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { MusicTrack } from '@shared/models/music-track.type';
import { Observable } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';

@Injectable({ providedIn: 'root' })
export class MusicTracksService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public getAll(sort = 'date', order = 'desc', limit?: number): Observable<MusicTrack[]> {
        let params = new HttpParams()
            .set('sort', sort.toLowerCase())
            .set('order', order.toLowerCase());

        if (limit) {
            params = params.set('limit', limit.toString());
        }

        return this._http.get<MusicTrack[]>('/downloads', { params }).pipe(
            withNotification(this._notification, null, 'Failed to load library')
        );
    }

    public delete(ids: number[]): Observable<void> {
        return this._http.delete<void>('/downloads', { body: ids });
    }

    public download(url: string): Observable<void> {
        return this._http.post<void>('/download', { url });
    }

    public downloadToPlayer(url: string): Observable<void> {
        return this._http.post<void>('/download/player', { url });
    }

    public syncToPlayer(): Observable<void> {
        return this._http.post<void>('/devices/sync', {});
    }
}
