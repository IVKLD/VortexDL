import { MusicSortOption } from '@app/pages/music-tracks-view/models/music-sort-option.enum';
import { MusicTrack } from '@shared/models/music-track.type';
import { SortComparator } from '@shared/models/sort-comparator.type';

export const MUSIC_SORT_COMPARATORS: Record<MusicSortOption, SortComparator<MusicTrack>> = {
    [MusicSortOption.NAME_ASC]: (a, b) =>
        a.title.toLowerCase().localeCompare(b.title.toLowerCase()),
    [MusicSortOption.NAME_DESC]: (a, b) =>
        b.title.toLowerCase().localeCompare(a.title.toLowerCase()),
    [MusicSortOption.DATE_DESC]: (a, b) => b.createdAt - a.createdAt,
    [MusicSortOption.DATE_ASC]: (a, b) => a.createdAt - b.createdAt,
};
