import { HttpClient, HttpContext } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { BACKGROUND_REQUEST } from '@shared/interceptors/background-request';
import { map, Observable, of, tap } from 'rxjs';
import { WaveformRdo } from './models/waveform-rdo.type';

@Injectable({ providedIn: 'root' })
export class PlayerWaveformService {
    private readonly _http = inject(HttpClient);
    private readonly cache = new Map<number, number[]>();
    private readonly maxCacheSize = 48;

    private store(trackId: number, samples: number[]): void {
        if (!samples.length) return;

        if (this.cache.size >= this.maxCacheSize) {
            const oldest = this.cache.keys().next().value;

            if (oldest !== undefined) {
                this.cache.delete(oldest);
            }
        }

        this.cache.set(trackId, samples);
    }

    public get(trackId: number): Observable<number[]> {
        const cached = this.cache.get(trackId);

        if (cached) {
            return of(cached);
        }

        const context = new HttpContext().set(BACKGROUND_REQUEST, true);

        return this._http.get<WaveformRdo>(`/stream/${trackId}/waveform`, { context }).pipe(
            map((response) => response.samples ?? []),
            tap((samples) => this.store(trackId, samples)),
        );
    }
}
