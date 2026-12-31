import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { SortComparator } from '@shared/models/sort-comparator.type';

export const SEARCH_SORT_COMPARATORS: Record<SearchSortOption, SortComparator<SearchTrackItemRdo>> = {
    [SearchSortOption.Relevance]: () => 0,
    [SearchSortOption.Popularity]: (a, b) =>
        (b.playbackCount ?? 0) - (a.playbackCount ?? 0),
    [SearchSortOption.DurationAsc]: (a, b) => (a.duration ?? 0) - (b.duration ?? 0),
    [SearchSortOption.DurationDesc]: (a, b) => (b.duration ?? 0) - (a.duration ?? 0),
    [SearchSortOption.TitleAsc]: (a, b) => a.title.localeCompare(b.title),
};
