import { computed, inject, Injectable, signal } from '@angular/core';
import { Observable } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { LoadingService } from '@app/services/loading.service';
import { SettingsState } from '@app/pages/settings-view/settings.state';
import { DEFAULT_SEARCH_SETTINGS } from '@app/pages/search-view/utils/default-search-settings.util';
import { DURATION_OPTIONS } from '@app/pages/search-view/utils/duration-options.util';
import { SORT_OPTIONS } from '@app/pages/search-view/utils/sort-options.util';
import { PlaylistDetails } from '@app/pages/search-view/models/playlist-details.type';
import { PlaylistSearchRdo } from '@app/pages/search-view/models/playlist-search-rdo.type';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchRdo } from '@app/pages/search-view/models/search-rdo.type';
import { SearchSettingsModel } from '@app/pages/search-view/models/search-settings-model.type';
import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { playlistUrlFromInput } from '@app/pages/search-view/utils/playlist-url-from-input.util';
import { loadingPlaylistSummary } from '@app/pages/search-view/utils/loading-playlist-summary.util';
import { SearchHistoryService } from './search-history.service';
import { SearchFilterService } from './search-filter.service';
import { SearchViewService } from './search-view.service';

@Injectable({ providedIn: 'root' })
export class SearchViewState {
    private readonly _api = inject(SearchViewService);
    private readonly _filter = inject(SearchFilterService);
    private readonly _history = inject(SearchHistoryService);
    private readonly _notification = inject(NotificationService);
    private readonly _settingsState = inject(SettingsState);
    private _searchRequestId = 0;
    private _playlistRequestId = 0;
    private _submittedQuery = '';

    public readonly query = signal<string>('');
    public readonly hasSearched = signal<boolean>(false);
    public readonly showHistory = signal<boolean>(false);
    public readonly rawTracks = signal<SearchTrackItemRdo[]>([]);
    public readonly playlists = signal<PlaylistSummary[]>([]);
    public readonly selectedPlaylist = signal<PlaylistDetails | null>(null);
    public readonly playlistPreview = signal<PlaylistSummary | null>(null);
    public readonly loading = inject(LoadingService).isLoading;
    public readonly hasMore = signal<boolean>(false);
    public readonly hasMorePlaylists = signal<boolean>(false);
    public readonly config = signal<SearchSettingsModel>(DEFAULT_SEARCH_SETTINGS);
    public readonly isPlaylistMode = computed(() => this.config().kind === SearchContentKind.Playlists);
    public readonly isYoutubePlaylistMode = computed(() =>
        this.isPlaylistMode() && this.config().provider === SearchProvider.YouTube
    );
    public readonly durationLabel = computed(() => {
        const dur = this.config().duration;
        return DURATION_OPTIONS.find((o) => o.value === dur)?.shortLabel ?? 'Duration';
    });
    public readonly sortLabel = computed(() => {
        const sort = this.config().sort;
        return SORT_OPTIONS.find((o) => o.value === sort)?.shortLabel ?? 'Sort';
    });
    public readonly results = computed(() => {
        const { duration, sort } = this.config();
        return this._filter.apply(this.rawTracks(), duration, sort);
    });

    private requestTracks(query: string, offset: number): Observable<SearchRdo> {
        const limit = this._settingsState.settingsModel().system?.limitPerPage ?? 20;
        const { provider, duration } = this.config();
        const dur = provider === SearchProvider.YouTube ? duration : undefined;
        return this._api.searchTracks(query, limit, offset, provider, dur);
    }

    private requestPlaylists(query: string, offset: number): Observable<PlaylistSearchRdo> {
        const limit = this._settingsState.settingsModel().system?.limitPerPage ?? 20;
        return this._api.searchPlaylists(query, limit, offset);
    }

    private refetchIfSearched(): void {
        if (this.hasSearched() && this._submittedQuery && !this.selectedPlaylist()) {
            this.search(this._submittedQuery);
        }
    }

    public setKind(kind: SearchContentKind) {
        if (this.config().kind === kind) return;
        this.config.update((c) => ({ ...c, kind }));
        this.refetchIfSearched();
    }

    public setProvider(provider: SearchProvider) {
        if (this.config().provider === provider) return;
        this.config.update((c) => ({ ...c, provider }));
        this.refetchIfSearched();
    }

    public setDuration(duration: SearchDurationFilter) {
        if (this.config().duration === duration) return;
        this.config.update((c) => ({ ...c, duration }));

        if (this.config().provider === SearchProvider.YouTube && this.hasSearched() && this._submittedQuery) {
            this.search(this._submittedQuery);
        }
    }

    public setSortOption(sort: SearchSortOption) {
        this.config.update((c) => ({ ...c, sort }));
    }

    public clear() {
        this._searchRequestId++;
        this._playlistRequestId++;
        this._submittedQuery = '';
        this.query.set('');
        this.hasSearched.set(false);
        this.showHistory.set(false);
        this.rawTracks.set([]);
        this.playlists.set([]);
        this.selectedPlaylist.set(null);
        this.playlistPreview.set(null);
        this.hasMore.set(false);
        this.hasMorePlaylists.set(false);
    }

    public search(query: string) {
        const trimmed = query.trim();

        if (!trimmed) {
            this.clear();
            return;
        }

        const searchId = ++this._searchRequestId;
        this._playlistRequestId++;
        this._submittedQuery = trimmed;
        this.query.set(trimmed);
        this.hasSearched.set(true);
        this.showHistory.set(false);
        this.selectedPlaylist.set(null);
        this.playlistPreview.set(null);
        this._history.add(trimmed);

        const playlistUrl = playlistUrlFromInput(trimmed);

        if (playlistUrl) {
            this.rawTracks.set([]);
            this.playlists.set([]);
            this.hasMore.set(false);
            this.hasMorePlaylists.set(false);
            this.openPlaylist(playlistUrl);
            return;
        }

        if (this.isPlaylistMode()) {
            this.rawTracks.set([]);
            this.hasMore.set(false);
            this.playlists.set([]);
            this.hasMorePlaylists.set(false);
            if (this.config().provider !== SearchProvider.SoundCloud) return;
            this.requestPlaylists(trimmed, 0).subscribe({
                next: (res) => {
                    if (searchId !== this._searchRequestId) return;
                    this.playlists.set(res.playlists);
                    this.hasMorePlaylists.set(res.hasMore);
                },
                error: (err) => {
                    if (searchId === this._searchRequestId) this._notification.error(parseErrorMessage(err, 'Playlist search failed'));
                },
            });
            return;
        }

        this.playlists.set([]);
        this.hasMorePlaylists.set(false);
        this.rawTracks.set([]);
        this.hasMore.set(false);
        this.requestTracks(trimmed, 0).subscribe({
            next: (res) => {
                if (searchId !== this._searchRequestId) return;
                this.rawTracks.set(res.tracks);
                this.hasMore.set(res.hasMore);
            },
            error: (err) => {
                if (searchId === this._searchRequestId) this._notification.error(parseErrorMessage(err, 'Search failed'));
            },
        });
    }

    public loadMore() {
        const q = this._submittedQuery;
        if (!q || this.loading()) return;
        const searchId = this._searchRequestId;

        if (this.isPlaylistMode()) {
            if (!this.hasMorePlaylists() || this.playlists().length === 0 ||
                this.config().provider !== SearchProvider.SoundCloud) {
                return;
            }

            this.requestPlaylists(q, this.playlists().length).subscribe({
                next: (res) => {
                    if (searchId !== this._searchRequestId) return;
                    const ids = new Set(this.playlists().map((p) => p.id));
                    this.playlists.update((prev) => [...prev, ...res.playlists.filter((p) => !ids.has(p.id))]);
                    this.hasMorePlaylists.set(res.hasMore);
                },
                error: (err) => {
                    if (searchId === this._searchRequestId) this._notification.error(parseErrorMessage(err, 'Playlist search failed'));
                },
            });
            return;
        }

        if (!this.hasMore() || this.rawTracks().length === 0) return;
        this.requestTracks(q, this.rawTracks().length).subscribe({
            next: (res) => {
                if (searchId !== this._searchRequestId) return;
                const ids = new Set(this.rawTracks().map((t) => t.id));
                this.rawTracks.update((prev) => [...prev, ...res.tracks.filter((t) => !ids.has(t.id))]);
                this.hasMore.set(res.hasMore);
            },
            error: (err) => {
                if (searchId === this._searchRequestId) this._notification.error(parseErrorMessage(err, 'Search failed'));
            },
        });
    }

    public openPlaylist(url: string, preview?: PlaylistSummary): void {
        const requestId = ++this._playlistRequestId;
        this._searchRequestId++;
        this.selectedPlaylist.set(null);
        this.playlistPreview.set(preview ?? loadingPlaylistSummary(url));
        this._api.resolvePlaylist(url).subscribe({
            next: (details) => {
                if (requestId !== this._playlistRequestId) return;
                this.playlistPreview.set(null);
                this.selectedPlaylist.set(details);
            },
            error: (err) => {
                if (requestId !== this._playlistRequestId) return;
                this.playlistPreview.set(null);
                this._notification.error(parseErrorMessage(err, 'Failed to load playlist'));
            },
        });
    }

    public closePlaylist(): void {
        this._playlistRequestId++;
        this.selectedPlaylist.set(null);
        this.playlistPreview.set(null);
    }
}
