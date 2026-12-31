import { PlaylistSummary } from '@shared/models/playlist-summary.type';

export interface LastPlaylist {
    url: string;
    summary: PlaylistSummary | null;
}
