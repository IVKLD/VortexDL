import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';

export interface LastPlaylist {
    url: string;
    summary: PlaylistSummary | null;
}
