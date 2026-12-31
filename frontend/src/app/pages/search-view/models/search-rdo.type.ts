import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';

export interface SearchRdo {
    tracks: SearchTrackItemRdo[];
    hasMore: boolean;
}
