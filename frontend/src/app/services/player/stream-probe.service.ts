import { HttpClient, HttpContext } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { BACKGROUND_REQUEST } from '@shared/interceptors/background-request';
import { firstValueFrom } from 'rxjs';

@Injectable({
    providedIn: 'root'
})
export class PlayerStreamProbeService {
    private readonly http = inject(HttpClient);

    /**
     * Asks the backend to probe the stream URL.
     * Resolves on 204 No Content, rejects with HttpErrorResponse on HTTP errors.
     */
    public probe(track: PlayableTrack): Promise<void> {
        const context = new HttpContext().set(BACKGROUND_REQUEST, true);
        return firstValueFrom(
            this.http.get<void>(`stream/${track.id}/probe`, {
                params: track.permalinkUrl ? { url: track.permalinkUrl } : {},
                context,
            })
        ).then(() => undefined);
    }
}
