import { PlaylistSummary } from '@shared/models/playlist-summary.type';

export interface PlaylistSearchRdo {
    playlists: PlaylistSummary[];
    hasMore: boolean;
}
