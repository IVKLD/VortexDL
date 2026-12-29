import { SearchTrackItemRdo } from './search-track.model';

export interface PlaylistSummary {
    id: string;
    title: string;
    author: string;
    artworkUrl?: string | null;
    trackCount: number;
    durationMs?: number | null;
    permalinkUrl: string;
}

export interface PlaylistDetails extends PlaylistSummary {
    tracks: SearchTrackItemRdo[];
}

export interface PlaylistSearchRdo {
    playlists: PlaylistSummary[];
    hasMore: boolean;
}
