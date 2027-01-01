import { Component, computed, inject } from '@angular/core';
import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { PlayerService } from '@app/services/player/player.service';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { ListViewShellComponent } from '@shared/components/list-view-shell/list-view-shell';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective
} from '@rx-angular/template/virtual-scrolling';
import { PlaylistSummary } from '@shared/models/playlist-summary.type';
import { SearchTrackItemRdo } from '@shared/models/search-track-item-rdo.type';
import { SearchSkeletonComponent } from './components/search-skeleton/search-skeleton';
import { SearchHistoryPanelComponent } from './components/search-history-panel/search-history-panel';
import { SearchResultItemComponent } from './components/search-result-item/search-result-item';
import { SearchPlaylistItemComponent } from './components/search-playlist-item/search-playlist-item';
import { SearchToolbarComponent } from './components/search-toolbar/search-toolbar';
import { SearchViewState } from './search-view.state';
import { SEARCH_HISTORY } from './search-history.token';
import { SEARCH_ROW_HEIGHT } from '@app/pages/search-view/constants/search-row-height.constant';
import { Router } from '@angular/router';

@Component({
    selector: 'app-search-view',
    imports: [
        SearchResultItemComponent,
        SearchPlaylistItemComponent,
        SearchHistoryPanelComponent,
        SearchSkeletonComponent,
        SearchToolbarComponent,
        MatProgressSpinner,
        RxVirtualScrollViewportComponent,
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollWindowDirective,
        EmptyPaneComponent,
        ListViewShellComponent,
    ],
    templateUrl: './search-view.html',
    styleUrl: './search-view.scss',
})
export class SearchView {
    private readonly _router = inject(Router);

    protected readonly player = inject(PlayerService);
    protected readonly history = inject(SEARCH_HISTORY);
    protected readonly state = inject(SearchViewState);

    protected readonly itemSize = SEARCH_ROW_HEIGHT;
    protected readonly isInitial = computed(() => !this.state.loading() && !this.state.hasSearched());

    protected readonly hasResults = computed(() =>
        this.state.isPlaylistMode()
            ? this.state.playlists().length > 0
            : this.state.results().length > 0
    );

    protected readonly isEmpty = computed(() =>
        this.state.hasSearched() && !this.state.loading() && !this.hasResults()
    );

    protected onViewRange(range: { start: number; end: number }) {
        const count = this.state.isPlaylistMode() ? this.state.playlists().length : this.state.results().length;
        const hasMore = this.state.isPlaylistMode() ? this.state.hasMorePlaylists() : this.state.hasMore();

        if (this.isInitial() || !hasMore || this.state.loading() || count === 0) return;

        if (range.end >= count - 3) {
            this.state.loadMore();
        }
    }

    protected togglePlay(track: SearchTrackItemRdo) {
        this.player.setQueue(this.state.results());
        this.player.play(track);
    }

    protected navigateToPlaylist(playlist: PlaylistSummary) {
        this._router.navigate(['/playlist'], {
            queryParams: { url: playlist.permalinkUrl },
        });
    }

    protected isCurrentPlaylist(playlist: PlaylistSummary): boolean {
        const current = this.player.currentPlaylist();
        return !!current && (current.id === playlist.id || current.permalinkUrl === playlist.permalinkUrl);
    }
}
