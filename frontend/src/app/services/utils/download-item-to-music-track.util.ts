import { AudioFormat } from '@shared/models/audio-format.enum';
import { MusicTrack } from '@shared/models/music-track.type';
import { DownloadItem } from '@app/services/models/download-item.type';

export function downloadItemToMusicTrack(item: DownloadItem): MusicTrack {
    return {
        ...item,
        format: item.format || AudioFormat.MP3,
        artworkUrl: item.artworkUrl || undefined,
        sourceUrl: item.sourceUrl || undefined,
        createdAt: item.createdAt || 0,
        size: item.size || 0,
    };
}
