import { SearchTrackItemRdo } from '@shared/models/search-track-item-rdo.type';

export interface SearchRdo {
    tracks: SearchTrackItemRdo[];
    hasMore: boolean;
}
