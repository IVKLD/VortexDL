import { HttpClient, HttpParams } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { MusicTracks } from '@shared/models/music-tracks.type';
import { Observable } from 'rxjs';

@Injectable({ providedIn: 'root' })
export class MusicTracksService {
    private readonly _http = inject(HttpClient);

    public getAll(sort = 'date', order = 'desc', limit?: number): Observable<MusicTracks> {
        let params = new HttpParams()
            .set('sort', sort.toLowerCase())
            .set('order', order.toLowerCase());

        if (limit) {
            params = params.set('limit', limit.toString());
        }

        return this._http.get<MusicTracks>('/downloads', { params });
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

    public downloadDirect(url: string): void {
        const link = document.createElement('a');
        link.href = `/api/download/direct?url=${encodeURIComponent(url)}`;
        link.download = '';
        document.body.appendChild(link);
        link.click();
        link.remove();
    }
}
