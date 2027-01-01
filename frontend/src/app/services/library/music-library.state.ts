import { computed, inject, Injectable, signal } from '@angular/core';
import { MusicTracksService } from '@app/services/library/music-tracks.service';
import { DownloadTrackingService } from '@app/services/downloads/download-tracking.service';
import { LoadingService } from '@shared/services/loading.service';
import { MusicTrack } from '@shared/models/music-track.type';
import { defer, finalize, Observable, tap } from 'rxjs';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { MusicSortOption } from '@app/services/library/models/music-sort-option.enum';
import { MUSIC_SORT_COMPARATORS } from '@app/services/library/constants/music-sort-comparators.constant';
import { SortModule } from '@shared/utils/sort-module.util';
import { TrackSearchService } from './track-search.service';
import { TrackSelectionService } from './track-selection.service';
import { logError } from '@shared/utils/log-error.util';

@Injectable({ providedIn: 'root' })
export class MusicLibraryState {
    private readonly _api = inject(MusicTracksService);
    private readonly _tracking = inject(DownloadTrackingService);
    public readonly selection = inject(TrackSelectionService);
    public readonly search = inject(TrackSearchService);

    private readonly _tracks = signal<MusicTrack[]>([]);
    private readonly _sortOption = signal<MusicSortOption>(MusicSortOption.DATE_DESC);
    private readonly _sorting = new SortModule<MusicTrack, MusicSortOption>(MUSIC_SORT_COMPARATORS);
    private readonly _pendingTrackOverlays = new Set<Map<number, MusicTrack | null>>();

    public readonly trackIds = computed<ReadonlySet<number>>(
        () => new Set(this._tracks().map((t) => t.id))
    );
    public readonly isLoading = inject(LoadingService).isLoading;
    public readonly tracks = this._tracks.asReadonly();
    public readonly sortOption = this._sortOption.asReadonly();

    public readonly sortedTracks = computed(() => {
        const tracks = this.search.hasQuery()
            ? this.search.filter(this._tracks())
            : this._tracks();
        return this._sorting.sort(tracks, this._sortOption());
    });

    constructor() {
        this.loadTracks();
        this._tracking.trackDownloaded$
            .pipe(takeUntilDestroyed())
            .subscribe({
                next: (track) => this.addTrack(track),
                error: logError('Track downloaded event error'),
            });
    }

    private createTrackOverlay(): Map<number, MusicTrack | null> {
        const overlay = new Map<number, MusicTrack | null>();
        this._pendingTrackOverlays.add(overlay);
        return overlay;
    }

    private applyTracksSnapshot(tracks: MusicTrack[], overlay: Map<number, MusicTrack | null>) {
        const byId = new Map(tracks.map((track) => [track.id, track]));

        for (const [id, track] of overlay) {
            if (track === null) byId.delete(id);
            else byId.set(id, track);
        }

        this._tracks.set([...byId.values()]);
    }

    private loadTracks() {
        this.refresh()
            .pipe(takeUntilDestroyed())
            .subscribe({
                error: logError('Failed to refresh tracks'),
            });
    }

    public isTrackLocal(id: number): boolean {
        return this.trackIds().has(id);
    }

    public addTrack(track: MusicTrack) {
        for (const overlay of this._pendingTrackOverlays) overlay.set(track.id, track);
        this._tracks.update((data) => {
            const index = data.findIndex((item) => item.id === track.id);
            if (index === -1) return [...data, track];

            const updated = [...data];
            updated[index] = track;
            return updated;
        });
    }

    public removeTracks(ids: number[]) {
        for (const id of ids) {
            for (const overlay of this._pendingTrackOverlays) overlay.set(id, null);
        }

        const idSet = new Set(ids);
        this._tracks.update((data) => data.filter((t) => !idSet.has(t.id)));
        this.selection.remove(ids);
    }

    public refresh(): Observable<MusicTrack[]> {
        return defer(() => {
            const overlay = this.createTrackOverlay();
            return this._api.getAll().pipe(
                tap((tracks) => this.applyTracksSnapshot(tracks, overlay)),
                finalize(() => this._pendingTrackOverlays.delete(overlay)),
            );
        });
    }

    public setSortOption(option: MusicSortOption) {
        this._sortOption.set(option);
    }
}
