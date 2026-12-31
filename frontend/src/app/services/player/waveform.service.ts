import { inject, Injectable } from '@angular/core';
import { map, Observable, of, tap } from 'rxjs';
import { PlayerWaveformApiService } from './waveform-api.service';

@Injectable({ providedIn: 'root' })
export class PlayerWaveformService {
    private readonly _api = inject(PlayerWaveformApiService);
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

        return this._api.get(trackId).pipe(
            map((response) => response.samples ?? []),
            tap((samples) => this.store(trackId, samples)),
        );
    }
}
