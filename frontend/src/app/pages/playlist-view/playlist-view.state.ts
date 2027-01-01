import { Injectable, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { PlaylistCacheService } from '@app/services/playlist/playlist-cache.service';
import { LoadingService } from '@shared/services/loading.service';
import { PlaylistDetails } from '@shared/models/playlist-details.type';
import { SupportedPlatform } from '@shared/models/supported-platform.enum';
import { catchError, EMPTY, Observable, Subject, switchAll, tap } from 'rxjs';
import { logError } from '@shared/utils/log-error.util';
import { PlaylistViewService } from './playlist-view.service';

@Injectable()
export class PlaylistViewState {
    private readonly _api = inject(PlaylistViewService);
    private readonly _cache = inject(PlaylistCacheService);
    private readonly _requests = new Subject<Observable<PlaylistDetails>>();
    private readonly _playlist = signal<PlaylistDetails | null>(null);

    public readonly loading = inject(LoadingService).isLoading;
    public readonly playlist = this._playlist.asReadonly();
    public readonly tracks = computed(() => this._playlist()?.tracks ?? []);

    constructor() {
        this._requests.pipe(switchAll(), takeUntilDestroyed()).subscribe({
            next: (details) => this._playlist.set(details),
            error: logError('Failed to load playlist'),
        });
    }

    private load(loader: Observable<PlaylistDetails>, key: string) {
        this._playlist.set(this._cache.get(key) ?? null);
        this._requests.next(loader.pipe(
            tap((details) => this._cache.set(key, details)),
            catchError((error) => {
                logError('Failed to load playlist')(error);
                return EMPTY;
            }),
        ));
    }

    private loadNormalized(raw: string, resolve: (value: string) => [string, Observable<PlaylistDetails>]) {
        const normalized = raw.trim();
        if (!normalized) return this.clear();
        const [key, loader] = resolve(normalized);
        this.load(loader, key);
    }

    public clear() {
        this._requests.next(EMPTY);
        this._playlist.set(null);
    }

    public loadByUrl(url: string) {
        this.loadNormalized(url, (value) => [`url:${value}`, this._api.resolvePlaylistByUrl(value)]);
    }

    public loadById(platform: SupportedPlatform, id: string) {
        this.loadNormalized(id, (value) => [`id:${platform}:${value}`, this._api.resolvePlaylistById(platform, value)]);
    }
}
