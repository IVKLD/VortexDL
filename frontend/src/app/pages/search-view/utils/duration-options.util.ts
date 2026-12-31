import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SortOptionItem } from '@app/pages/search-view/models/sort-option-item.type';

export const DURATION_OPTIONS: SortOptionItem<SearchDurationFilter>[] = [
    { label: 'Any length', shortLabel: 'Any length', value: SearchDurationFilter.Any, icon: 'all_inclusive' },
    { label: 'Short (< 2 min)', shortLabel: 'Short (< 2m)', value: SearchDurationFilter.Short, icon: 'timer' },
    { label: 'Medium (2 – 10 min)', shortLabel: 'Medium (2-10m)', value: SearchDurationFilter.Medium, icon: 'schedule' },
    { label: 'Long (10 – 30 min)', shortLabel: 'Long (10-30m)', value: SearchDurationFilter.Long, icon: 'timelapse' },
    { label: 'Mixes / Sets (> 30 min)', shortLabel: 'Mixes (> 30m)', value: SearchDurationFilter.Epic, icon: 'queue_music' },
];
