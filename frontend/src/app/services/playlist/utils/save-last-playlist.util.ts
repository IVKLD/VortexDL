import { LastPlaylist } from '@shared/models/last-playlist.type';
import { LAST_PLAYLIST_STORAGE_KEY } from '@app/services/playlist/constants/last-playlist-storage-key.constant';

export function saveLastPlaylist(lastPlaylist: LastPlaylist) {
    try {
        localStorage.setItem(LAST_PLAYLIST_STORAGE_KEY, JSON.stringify(lastPlaylist));
    } catch {
        // Ignore localStorage errors
    }
}
