import { LAST_PLAYLIST_STORAGE_KEY } from '@app/services/constants/last-playlist-storage-key.constant';

export function clearLastPlaylist() {
    try {
        localStorage.removeItem(LAST_PLAYLIST_STORAGE_KEY);
    } catch {
        // Ignore localStorage errors
    }
}
