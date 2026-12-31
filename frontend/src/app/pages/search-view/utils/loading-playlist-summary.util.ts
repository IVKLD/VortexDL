import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';

export function loadingPlaylistSummary(url: string): PlaylistSummary {
    return {
        id: `loading:${url}`,
        title: '',
        author: '',
        artworkUrl: null,
        trackCount: 0,
        durationMs: null,
        permalinkUrl: url,
    };
}
