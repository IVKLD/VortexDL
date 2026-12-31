import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';
import { SortOptionItem } from '@app/pages/search-view/models/sort-option-item.type';

export const SORT_OPTIONS: SortOptionItem<SearchSortOption>[] = [
    { label: 'Relevance', shortLabel: 'Relevance', value: SearchSortOption.Relevance, icon: 'auto_awesome' },
    { label: 'Popularity (Views / Plays)', shortLabel: 'Popularity', value: SearchSortOption.Popularity, icon: 'trending_up' },
    { label: 'Shortest first', shortLabel: 'Shortest', value: SearchSortOption.DurationAsc, icon: 'arrow_upward' },
    { label: 'Longest first', shortLabel: 'Longest', value: SearchSortOption.DurationDesc, icon: 'arrow_downward' },
    { label: 'Title (A-Z)', shortLabel: 'Title (A-Z)', value: SearchSortOption.TitleAsc, icon: 'sort_by_alpha' },
];
