import { Injectable, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable } from 'rxjs';
import { PlaylistDetails } from '@shared/models/playlist-details.type';
import { PlaylistSearchRdo } from '@app/pages/search-view/models/playlist-search-rdo.type';
import { SearchRdo } from '@app/pages/search-view/models/search-rdo.type';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';

@Injectable({ providedIn: 'root' })
export class SearchViewService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public searchTracks(
        query: string,
        limit = 20,
        offset = 0,
        provider?: SearchProvider,
        duration?: SearchDurationFilter
    ): Observable<SearchRdo> {
        const params: Record<string, string | number> = { query, limit, offset };
        if (provider) params['provider'] = provider;
        if (duration && duration !== SearchDurationFilter.Any) params['duration'] = duration;
        return this._http.get<SearchRdo>('/search/tracks', { params }).pipe(
            withNotification(this._notification, null, 'Search failed')
        );
    }

    public searchPlaylists(query: string, limit = 20, offset = 0): Observable<PlaylistSearchRdo> {
        return this._http.get<PlaylistSearchRdo>('/search/playlists', {
            params: { query, limit, offset },
        }).pipe(
            withNotification(this._notification, null, 'Playlist search failed')
        );
    }

    public resolvePlaylist(url: string): Observable<PlaylistDetails> {
        return this._http.post<PlaylistDetails>('/playlists/resolve', { url }).pipe(
            withNotification(this._notification, null, 'Failed to load playlist')
        );
    }
}
