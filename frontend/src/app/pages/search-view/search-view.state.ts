import { computed, inject, Injectable, signal } from '@angular/core';
import { Router } from '@angular/router';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { SettingsState } from '@app/pages/settings-view/settings.state';
import { DEFAULT_SEARCH_SETTINGS } from '@app/pages/search-view/constants/default-search-settings.constant';
import { DURATION_OPTIONS } from '@app/pages/search-view/constants/duration-options.constant';
import { SORT_OPTIONS } from '@app/pages/search-view/constants/sort-options.constant';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchSettingsModel } from '@app/pages/search-view/models/search-settings-model.type';
import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { appendUnique } from '@app/pages/search-view/utils/append-unique.util';
import { playlistUrlFromInput } from '@app/pages/search-view/utils/playlist-url-from-input.util';
import { SEARCH_SORT_COMPARATORS } from '@app/pages/search-view/constants/search-sort-comparators.constant';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { SortModule } from '@shared/utils/sort-module.util';
import { SEARCH_HISTORY } from './search-history.token';
import { SearchFilterService } from './search-filter.service';
import { SearchViewService } from './search-view.service';

@Injectable({ providedIn: 'root' })
export class SearchViewState {
    private readonly _api = inject(SearchViewService);
    private readonly _filter = inject(SearchFilterService);
    private readonly _history = inject(SEARCH_HISTORY);
    private readonly _notification = inject(NotificationService);
    private readonly _router = inject(Router);
    private readonly _settingsState = inject(SettingsState);
    private _searchRequestId = 0;
    private _submittedQuery = '';
    private readonly _loading = signal(false);
    private readonly _sorting = new SortModule<SearchTrackItemRdo, SearchSortOption>(SEARCH_SORT_COMPARATORS);

    public readonly query = signal<string>('');
    public readonly hasSearched = signal<boolean>(false);
    public readonly showHistory = signal<boolean>(false);
    public readonly rawTracks = signal<SearchTrackItemRdo[]>([]);
    public readonly playlists = signal<PlaylistSummary[]>([]);
    public readonly loading = this._loading.asReadonly();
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
        const filtered = this._filter.filterByDuration(this.rawTracks(), duration);
        return this._sorting.sort(filtered, sort);
    });

    private async searchTracks(query: string, offset: number, append: boolean): Promise<void> {
        const limit = this._settingsState.settingsModel().system?.limitPerPage ?? 20;
        const { provider, duration } = this.config();
        const dur = provider === SearchProvider.YouTube ? duration : undefined;
        const requestId = ++this._searchRequestId;
        this._loading.set(true);

        try {
            const result = await firstValueFrom(this._api.searchTracks(query, limit, offset, provider, dur));
            if (requestId !== this._searchRequestId) return;

            this.rawTracks.update((prev) => append ? appendUnique(prev, result.tracks) : result.tracks);
            this.hasMore.set(result.hasMore);
        } catch (err) {
            if (requestId === this._searchRequestId) {
                this._notification.error(parseErrorMessage(err, 'Search failed'));
            }
        } finally {
            if (requestId === this._searchRequestId) this._loading.set(false);
        }
    }

    private async searchPlaylists(query: string, offset: number, append: boolean): Promise<void> {
        const limit = this._settingsState.settingsModel().system?.limitPerPage ?? 20;
        const requestId = ++this._searchRequestId;
        this._loading.set(true);

        try {
            const result = await firstValueFrom(this._api.searchPlaylists(query, limit, offset));
            if (requestId !== this._searchRequestId) return;

            this.playlists.update((prev) => append ? appendUnique(prev, result.playlists) : result.playlists);
            this.hasMorePlaylists.set(result.hasMore);
        } catch (err) {
            if (requestId === this._searchRequestId) {
                this._notification.error(parseErrorMessage(err, 'Playlist search failed'));
            }
        } finally {
            if (requestId === this._searchRequestId) this._loading.set(false);
        }
    }

    private clearResults() {
        this._loading.set(false);
        this.rawTracks.set([]);
        this.hasMore.set(false);
        this.playlists.set([]);
        this.hasMorePlaylists.set(false);
    }

    private refetchIfSearched() {
        if (this.hasSearched() && this._submittedQuery) {
            this.search(this._submittedQuery);
        }
    }

    private navigateToPlaylist(url: string, preview?: PlaylistSummary) {
        this._router.navigate(['/playlist'], {
            queryParams: { url },
            state: preview ? { preview } : undefined,
        });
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

    public async search(query: string): Promise<void> {
        const trimmed = query.trim();

        if (!trimmed) {
            this._searchRequestId++;
            this._submittedQuery = '';
            this.query.set('');
            this.hasSearched.set(false);
            this.showHistory.set(false);
            this.clearResults();
            return;
        }

        const playlistUrl = playlistUrlFromInput(trimmed);

        if (playlistUrl) {
            this.query.set(this._submittedQuery);
            this.showHistory.set(false);
            this._history.add(trimmed);
            this.navigateToPlaylist(playlistUrl);
            return;
        }

        this._submittedQuery = trimmed;
        this.query.set(trimmed);
        this.hasSearched.set(true);
        this.showHistory.set(false);
        this._history.add(trimmed);
        this.clearResults();

        if (this.isPlaylistMode() && this.config().provider !== SearchProvider.SoundCloud) return;

        if (this.isPlaylistMode()) {
            await this.searchPlaylists(trimmed, 0, false);

            return;
        }

        await this.searchTracks(trimmed, 0, false);
    }

    public async loadMore(): Promise<void> {
        const q = this._submittedQuery;
        if (!q || this.loading()) return;

        if (this.isPlaylistMode()) {
            if (!this.hasMorePlaylists() || this.playlists().length === 0 ||
                this.config().provider !== SearchProvider.SoundCloud) return;
            await this.searchPlaylists(q, this.playlists().length, true);
            return;
        }

        if (!this.hasMore() || this.rawTracks().length === 0) return;
        await this.searchTracks(q, this.rawTracks().length, true);
    }

    public openPlaylist(playlist: PlaylistSummary) {
        this.navigateToPlaylist(playlist.permalinkUrl, playlist);
    }
}
