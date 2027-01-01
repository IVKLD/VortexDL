import { HttpClient } from '@angular/common/http';
import { Injectable, inject } from '@angular/core';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';
import { PlaylistDetails } from '@shared/models/playlist-details.type';
import { SupportedPlatform } from '@shared/models/supported-platform.enum';
import { Observable } from 'rxjs';

@Injectable({
    providedIn: 'root'
})
export class PlaylistViewService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    private get(path: string, params: Record<string, string>): Observable<PlaylistDetails> {
        return this._http.get<PlaylistDetails>(path, { params }).pipe(
            withNotification(this._notification, null, 'Failed to load playlist')
        );
    }

    public resolvePlaylistByUrl(url: string): Observable<PlaylistDetails> {
        return this.get('/playlists/resolve', { url });
    }

    public resolvePlaylistById(platform: SupportedPlatform, id: string): Observable<PlaylistDetails> {
        return this.get('/playlists/by-id', { platform, id });
    }
}
