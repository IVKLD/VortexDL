import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';

export interface PlaylistDetails extends PlaylistSummary {
    tracks: SearchTrackItemRdo[];
}
