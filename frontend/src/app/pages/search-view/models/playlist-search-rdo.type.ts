import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';

export interface PlaylistSearchRdo {
    playlists: PlaylistSummary[];
    hasMore: boolean;
}
