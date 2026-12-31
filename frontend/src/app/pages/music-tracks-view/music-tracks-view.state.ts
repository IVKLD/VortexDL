import { computed, inject, Injectable, signal } from '@angular/core';
import { MusicTracksService } from '@app/pages/music-tracks-view/music-tracks.service';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { LoadingService } from '@app/services/loading.service';
import { MusicTrack } from '@shared/models/music-track.type';
import { Observable, tap } from 'rxjs';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { MusicSortOption } from '@app/pages/music-tracks-view/models/music-sort-option.enum';
import { MUSIC_SORT_COMPARATORS } from '@app/pages/music-tracks-view/constants/music-sort-comparators.constant';
import { SortModule } from '@shared/utils/sort-module.util';
import { TrackSearch } from './track-search.service';
import { TrackSelection } from './track-selection.service';

@Injectable({ providedIn: 'root' })
export class MusicTracksViewState {
    private readonly _api = inject(MusicTracksService);
    private readonly _tracking = inject(DownloadTrackingService);
    public readonly selection = inject(TrackSelection);
    public readonly search = inject(TrackSearch);

    private readonly _tracks = signal<MusicTrack[]>([]);
    private readonly _sortOption = signal<MusicSortOption>(MusicSortOption.DATE_DESC);
    private readonly _sorting = new SortModule<MusicTrack, MusicSortOption>(MUSIC_SORT_COMPARATORS);

    public readonly trackIds = computed<ReadonlySet<number>>(
        () => new Set(this._tracks().map((t) => t.id))
    );
    public readonly isLoading = inject(LoadingService).isLoading;
    public readonly tracks = this._tracks.asReadonly();
    public readonly sortOption = this._sortOption.asReadonly();

    public readonly sortedTracks = computed(() => {
        if (this.search.hasQuery()) {
            return this.search.filter(this._tracks());
        }

        return this._sorting.sort(this._tracks(), this._sortOption());
    });

    constructor() {
        this.loadTracks();
        this._tracking.trackDownloaded$
            .pipe(takeUntilDestroyed())
            .subscribe((track) => this.addTrack(track));
    }

    private loadTracks() {
        this._api
            .getAll()
            .pipe(takeUntilDestroyed())
            .subscribe({ next: this._tracks.set });
    }

    public isTrackLocal(id: number): boolean {
        return this.trackIds().has(id);
    }

    public addTrack(track: MusicTrack) {
        this._tracks.update((data) => [...data, track]);
    }

    public removeTracks(ids: number[]) {
        const idSet = new Set(ids);
        this._tracks.update((data) => data.filter((t) => !idSet.has(t.id)));
        this.selection.remove(ids);
    }

    public refresh(): Observable<MusicTrack[]> {
        return this._api.getAll().pipe(tap(this._tracks.set));
    }

    public setSortOption(option: MusicSortOption) {
        this._sortOption.set(option);
    }
}
