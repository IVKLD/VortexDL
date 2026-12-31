import { LastPlaylist } from '@app/services/models/last-playlist.type';
import { LAST_PLAYLIST_STORAGE_KEY } from '@app/services/constants/last-playlist-storage-key.constant';

export function saveLastPlaylist(lastPlaylist: LastPlaylist) {
    try {
        const summary = lastPlaylist.summary;
        const data: LastPlaylist = {
            url: lastPlaylist.url,
            summary: summary
                ? {
                    id: summary.id,
                    title: summary.title,
                    author: summary.author,
                    artworkUrl: summary.artworkUrl,
                    trackCount: summary.trackCount,
                    durationMs: summary.durationMs,
                    permalinkUrl: summary.permalinkUrl,
                }
                : null,
        };
        localStorage.setItem(LAST_PLAYLIST_STORAGE_KEY, JSON.stringify(data));
    } catch {
        // Ignore localStorage errors
    }
}
