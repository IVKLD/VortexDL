import { HttpClient, HttpContext } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { BACKGROUND_REQUEST } from '@shared/interceptors/background-request';
import { Observable } from 'rxjs';
import { WaveformRdo } from './models/waveform-rdo.type';

@Injectable({ providedIn: 'root' })
export class PlayerWaveformApiService {
    private readonly _http = inject(HttpClient);

    public get(trackId: number): Observable<WaveformRdo> {
        const context = new HttpContext().set(BACKGROUND_REQUEST, true);

        return this._http.get<WaveformRdo>(`/stream/${trackId}/waveform`, { context });
    }
}
