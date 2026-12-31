import { computed, inject, Injectable, signal } from '@angular/core';
import { MusicTracksService } from '@app/pages/music-tracks-view/music-tracks.service';
import { LoadingService } from '@app/services/loading.service';
import { MusicTrack } from '@shared/models/music-track.type';
import { Observable, tap } from 'rxjs';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { MusicSortOption } from '@app/pages/music-tracks-view/models/music-sort-option.enum';
import { TrackSearch } from './track-search.service';
import { TrackSelection } from './track-selection.service';


@Injectable({ providedIn: 'root' })
export class MusicTracksViewState {
    private readonly _api = inject(MusicTracksService);
    public readonly selection = inject(TrackSelection);
    public readonly search = inject(TrackSearch);

    private readonly _tracks = signal<MusicTrack[]>([]);
    private readonly _sortOption = signal<MusicSortOption>(MusicSortOption.DATE_DESC);
    private readonly _trackIds = computed(() => new Set(this._tracks().map((t) => t.id)));

    public readonly isLoading = inject(LoadingService).isLoading;
    public readonly tracks = this._tracks.asReadonly();
    public readonly sortOption = this._sortOption.asReadonly();

    public readonly sortedTracks = computed(() => {
        if (this.search.hasQuery()) {
            return this.search.filter(this._tracks());
        }

        const [sort, order] = this._sortOption().split('-');
        const sorted = this._tracks().map((track) => ({
            track,
            key: sort === 'name' ? track.title.toLowerCase() : track.createdAt,
        }));
        sorted.sort((a, b) => {
            const cmp = typeof a.key === 'string'
                ? a.key.localeCompare(b.key as string)
                : (a.key as number) - (b.key as number);
            return order === 'desc' ? -cmp : cmp;
        });
        return sorted.map(({ track }) => track);
    });

    constructor() {
        this.loadTracks();
    }

    private loadTracks(): void {
        this._api
            .getAll()
            .pipe(takeUntilDestroyed())
            .subscribe({ next: this._tracks.set });
    }

    public isTrackLocal(id: number): boolean {
        return this._trackIds().has(id);
    }

    public addTrack(track: MusicTrack): void {
        this._tracks.update((data) => [...data, track]);
    }

    public removeTracks(ids: number[]): void {
        const idSet = new Set(ids);
        this._tracks.update((data) => data.filter((t) => !idSet.has(t.id)));
        this.selection.remove(ids);
    }

    public refresh(): Observable<MusicTrack[]> {
        return this._api.getAll().pipe(tap(this._tracks.set));
    }

    public setSortOption(option: MusicSortOption): void {
        this._sortOption.set(option);
    }
}
