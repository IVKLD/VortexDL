import { Component, DestroyRef, Injector, OnInit, computed, inject, input, output, signal } from '@angular/core';
import { NgOptimizedImage } from '@angular/common';
import { toObservable, takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { EMPTY, Observable, catchError, distinctUntilChanged, switchMap, tap } from 'rxjs';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatTooltip } from '@angular/material/tooltip';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective,
} from '@rx-angular/template/virtual-scrolling';
import { NotificationService } from '@app/services/notification.service';
import { PlayerService } from '@app/services/player.service';
import { LastPlaylistService } from '@app/services/last-playlist.service';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { PlatformChipComponent } from '@shared/components/platform-chip/platform-chip.component';
import { DurationPipe } from '@shared/pipes/duration.pipe';
import { PlatformPipe } from '@shared/pipes/platform.pipe';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { artworkSrcset } from '@shared/utils/artwork-srcset.util';
import { PlaylistDetails } from '@app/pages/search-view/models/playlist-details.type';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { SearchViewService } from '@app/pages/search-view/search-view.service';
import { SEARCH_ROW_HEIGHT } from '@app/pages/search-view/constants/search-row-height.constant';
import { SearchResultItemComponent } from '@app/pages/search-view/components/search-result-item/search-result-item';
import { SearchSkeletonComponent } from '@app/pages/search-view/components/search-skeleton/search-skeleton';

@Component({
    selector: 'app-playlist-details',
    imports: [
        NgOptimizedImage,
        MatIcon,
        MatIconButton,
        MatTooltip,
        RxVirtualScrollViewportComponent,
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollWindowDirective,
        EmptyPaneComponent,
        PlatformChipComponent,
        DurationPipe,
        PlatformPipe,
        SearchResultItemComponent,
        SearchSkeletonComponent,
    ],
    templateUrl: './playlist-details.component.html',
    styleUrl: './playlist-details.component.scss',
})
export class PlaylistDetailsComponent implements OnInit {
    private readonly _api = inject(SearchViewService);
    private readonly _destroyRef = inject(DestroyRef);
    private readonly _injector = inject(Injector);
    private readonly _notification = inject(NotificationService);
    private readonly _lastPlaylist = inject(LastPlaylistService);

    protected readonly player = inject(PlayerService);

    public readonly url = input.required<string>();
    public readonly preview = input<PlaylistSummary | null>(null);
    private readonly _loading = signal(true);
    private readonly _resolvedPlaylist = signal<PlaylistSummary | null>(null);
    private readonly _tracks = signal<SearchTrackItemRdo[]>([]);
    protected readonly itemSize = SEARCH_ROW_HEIGHT;
    protected readonly totalDurationMs = computed(() => {
        const tracks = this.tracks();
        const total = tracks.reduce((sum, track) => sum + (track.duration ?? 0), 0);
        return total > 0 ? total : (this.playlist()?.durationMs ?? 0);
    });
    protected readonly artworkSrcset = artworkSrcset;
    public readonly loading = this._loading.asReadonly();
    public readonly tracks = this._tracks.asReadonly();
    public readonly playlist = computed(() => this._resolvedPlaylist() ?? this.preview());
    public readonly back = output<void>();

    private reset() {
        this._loading.set(true);
        this._resolvedPlaylist.set(null);
        this._tracks.set([]);
    }

    private resolvePlaylist(url: string): Observable<PlaylistDetails> {
        return this._api.resolvePlaylist(url).pipe(
            catchError((err) => {
                this._loading.set(false);
                this._notification.error(parseErrorMessage(err, 'Failed to load playlist'));
                this.back.emit();
                return EMPTY;
            }),
        );
    }

    protected onPlayTrack(track: SearchTrackItemRdo) {
        const playlist = this.playlist();
        if (!playlist) return;
        this.player.playPlaylist(playlist, this.tracks(), track);
    }

    public ngOnInit() {
        toObservable(this.url, { injector: this._injector }).pipe(
            distinctUntilChanged(),
            tap(() => this.reset()),
            switchMap((url) => this.resolvePlaylist(url)),
            takeUntilDestroyed(this._destroyRef),
        ).subscribe((details) => {
            this._loading.set(false);
            this._resolvedPlaylist.set(details);
            this._tracks.set(details.tracks);
            this._lastPlaylist.remember(this.url(), details);
        });
    }
}
