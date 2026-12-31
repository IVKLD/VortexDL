import { PlaylistSummary } from '@shared/models/playlist-summary.type';
import { SearchTrackItemRdo } from '@shared/models/search-track-item-rdo.type';

export interface PlaylistDetails extends PlaylistSummary {
    tracks: SearchTrackItemRdo[];
}
