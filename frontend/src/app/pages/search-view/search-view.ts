import { Component, computed, inject } from '@angular/core';
import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { PlayerService } from '@app/services/player.service';
import { TrackActionsService } from '@app/services/track-actions.service';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { ListViewShellComponent } from '@shared/components/list-view-shell/list-view-shell';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective
} from '@rx-angular/template/virtual-scrolling';
import { PlaylistSummary, SearchProvider, SearchTrackItemRdo } from './models/search-view.model';
import { SearchSkeletonComponent } from './components/search-skeleton/search-skeleton';
import { SearchHistoryPanelComponent } from './components/search-history-panel/search-history-panel';
import { SearchResultItemComponent } from './components/search-result-item/search-result-item';
import { SearchPlaylistItemComponent } from './components/search-playlist-item/search-playlist-item';
import { PlaylistViewComponent } from './components/playlist-view/playlist-view.component';
import { SearchToolbarComponent } from './components/search-toolbar/search-toolbar';
import { SearchViewState } from './search-view.state';
import { SearchHistoryService } from './search-history.service';

@Component({
    selector: 'app-search-view',
    imports: [
        SearchResultItemComponent,
        SearchPlaylistItemComponent,
        PlaylistViewComponent,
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
    private readonly _tracksState = inject(MusicTracksViewState);
    protected readonly actions = inject(TrackActionsService);
    protected readonly tracking = inject(DownloadTrackingService);
    protected readonly player = inject(PlayerService);
    protected readonly history = inject(SearchHistoryService);
    protected readonly state = inject(SearchViewState);

    protected readonly isYoutubePlaylistMode = computed(() =>
        this.state.isPlaylistMode() && this.state.config().provider === SearchProvider.YouTube
    );

    protected readonly isInitial = computed(() => {
        if (this.state.loading()) {
            return false;
        }
        return !this.state.hasSearched();
    });

    protected readonly hasResults = computed(() =>
        this.state.isPlaylistMode()
            ? this.state.playlists().length > 0
            : this.state.results().length > 0
    );

    protected readonly isEmpty = computed(() =>
        !this.isInitial() && this.state.hasSearched() && !this.state.loading() && !this.hasResults()
    );

    protected readonly downloadedIds = computed(() => new Set(this._tracksState.tracks().map(t => t.id)));
    protected readonly downloadingIds = computed(() => new Set(this.tracking.activeDownloads().map(d => d.id)));

    protected onViewRange(range: { start: number; end: number }) {
        const count = this.state.isPlaylistMode() ? this.state.playlists().length : this.state.results().length;
        const hasMore = this.state.isPlaylistMode() ? this.state.hasMorePlaylists() : this.state.hasMore();

        if (this.isInitial() || !hasMore || this.state.loading() || count === 0) return;

        if (range.end >= count - 3) {
            this.state.loadMore();
        }
    }

    protected selectHistoryItem(item: string) {
        this.state.search(item);
    }

    protected togglePlay(track: SearchTrackItemRdo) {
        this.player.setQueue(this.state.results());
        this.player.play(track);
    }

    protected openPlaylist(playlist: PlaylistSummary) {
        this.state.openPlaylist(playlist.permalinkUrl, false, playlist);
    }

    protected playPlaylist(playlist: PlaylistSummary) {
        this.state.openPlaylist(playlist.permalinkUrl, true, playlist);
    }

    protected isCurrentPlaylist(playlist: PlaylistSummary): boolean {
        const current = this.player.currentPlaylist();
        return !!current && (current.id === playlist.id || current.permalinkUrl === playlist.permalinkUrl);
    }

    protected downloadTrack(track: SearchTrackItemRdo) {
        this.actions.enqueueDownload(track);
    }

    protected downloadDirect(track: SearchTrackItemRdo) {
        this.actions.downloadDirect(track);
    }

    protected deleteTrack(track: SearchTrackItemRdo) {
        this.actions.delete([track.id]);
    }
}
