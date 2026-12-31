import { CustomRoute } from '@app/models/custom-route.type';
import { HeaderFeature } from '@shared/components/bricks/header/models/header-feature.enum';
import { HeaderSortOption } from '@shared/components/bricks/header/models/header-sort-option.type';
import { DashboardView } from './pages/dashboard-view/dashboard-view';
import { MusicTracksView } from './pages/music-tracks-view/music-tracks-view';
import { MusicSortOption } from '@app/pages/music-tracks-view/models/music-sort-option.enum';
import { MusicTracksViewState } from './pages/music-tracks-view/music-tracks-view.state';
import { TrackSearch } from './pages/music-tracks-view/track-search.service';
import { SearchView } from './pages/search-view/search-view';
import { SearchViewState } from './pages/search-view/search-view.state';
import { PlaylistView } from './pages/playlist-view/playlist-view';
import { SettingsView } from './pages/settings-view/settings-view.component';
import { inject } from '@angular/core';
import { form } from '@angular/forms/signals';

export const routes: CustomRoute[] = [
    {
        path: '',
        title: 'Dashboard',
        data: {
            header: {
                features: [HeaderFeature.Stats],
            },
        },
        component: DashboardView,
    },
    {
        path: 'musics',
        title: 'Musics',
        resolve: {
            headerSearch: () => ({
                formField: inject(TrackSearch).form,
            }),
            headerSort: () => {
                const state = inject(MusicTracksViewState);
                return {
                    value: state.sortOption,
                    onSortChange: (sort: MusicSortOption) => state.setSortOption(sort),
                };
            },
        },
        data: {
            header: {
                features: [HeaderFeature.Stats, HeaderFeature.Search],
                searchPlaceholder: 'Search in library...',
                sortOptions: [
                    { label: 'Newest First', shortLabel: 'Newest', value: MusicSortOption.DATE_DESC, icon: 'clock_arrow_down' },
                    { label: 'Oldest First', shortLabel: 'Oldest', value: MusicSortOption.DATE_ASC, icon: 'clock_arrow_up' },
                    { label: 'Alphabetical (A-Z)', shortLabel: 'A-Z', value: MusicSortOption.NAME_ASC, icon: 'sort_by_alpha' },
                    { label: 'Alphabetical (Z-A)', shortLabel: 'Z-A', value: MusicSortOption.NAME_DESC, icon: 'sort_by_alpha' },
                ] as HeaderSortOption<MusicSortOption>[],
            },
        },
        component: MusicTracksView,
    },
    {
        path: 'search',
        title: 'Search',
        resolve: {
            headerSearch: () => {
                const state = inject(SearchViewState);
                return {
                    formField: form(state.query),
                    onFocus: () => state.showHistory.set(true),
                    onBlur: () => state.showHistory.set(false),
                    onSubmit: (q: string) => state.search(q),
                };
            },
        },
        data: {
            header: {
                features: [HeaderFeature.Stats, HeaderFeature.Search],
                searchPlaceholder: 'Search YouTube & SoundCloud...',
            },
        },
        component: SearchView,
    },
    {
        path: 'playlist',
        title: 'Playlist',
        data: {
            header: {
                features: [HeaderFeature.Stats],
            },
        },
        component: PlaylistView,
    },
    {
        path: 'settings',
        title: 'Settings',
        data: {
            header: {
                features: [HeaderFeature.Stats],
            },
        },
        component: SettingsView,
    },
];
