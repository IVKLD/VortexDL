import { SearchDurationFilter, SearchSortOption } from './search-filter.model';

export enum SearchProvider {
    YouTube = 'youtube',
    SoundCloud = 'soundcloud',
}

export enum SearchContentKind {
    Tracks = 'tracks',
    Playlists = 'playlists',
}

export interface SearchSettingsModel {
    kind: SearchContentKind;
    provider: SearchProvider;
    duration: SearchDurationFilter;
    sort: SearchSortOption;
}

export const DEFAULT_SEARCH_SETTINGS: SearchSettingsModel = {
    kind: SearchContentKind.Tracks,
    provider: SearchProvider.SoundCloud,
    duration: SearchDurationFilter.Any,
    sort: SearchSortOption.Relevance,
};
