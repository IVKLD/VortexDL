import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { LastPlaylist } from '@app/services/models/last-playlist.type';
import { LAST_PLAYLIST_STORAGE_KEY } from '@app/services/constants/last-playlist-storage-key.constant';

export function loadLastPlaylist(): LastPlaylist | null {
    try {
        const raw = localStorage.getItem(LAST_PLAYLIST_STORAGE_KEY);
        if (!raw) return null;
        const parsed: unknown = JSON.parse(raw);
        if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return null;
        const { url, summary } = parsed as Record<string, unknown>;
        if (typeof url !== 'string' || !url.trim()) return null;
        const validSummary = summary && typeof summary === 'object' && !Array.isArray(summary)
            ? summary as PlaylistSummary
            : null;
        return { url, summary: validSummary };
    } catch {
        return null;
    }
}
