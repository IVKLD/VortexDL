import { Injectable, inject } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Observable } from 'rxjs';
import { PlaylistDetails, PlaylistSearchRdo, SearchRdo } from './models/search-view.model';

@Injectable({ providedIn: 'root' })
export class SearchViewService {
    private readonly _http = inject(HttpClient);

    public searchTracks(
        query: string,
        limit = 20,
        offset = 0,
        provider?: string,
        duration?: string
    ): Observable<SearchRdo> {
        const params: Record<string, string | number> = { query, limit, offset };
        if (provider) params['provider'] = provider;
        if (duration && duration !== 'any') params['duration'] = duration;
        return this._http.get<SearchRdo>('/search/tracks', { params });
    }

    public searchPlaylists(query: string, limit = 20, offset = 0): Observable<PlaylistSearchRdo> {
        return this._http.get<PlaylistSearchRdo>('/search/playlists', {
            params: { query, limit, offset },
        });
    }

    public resolvePlaylist(url: string): Observable<PlaylistDetails> {
        return this._http.post<PlaylistDetails>('/playlists/resolve', { url });
    }
}
