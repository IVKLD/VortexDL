import { DownloadStatus } from '@app/services/models/download-status.enum';
import { MusicTrack } from '@shared/models/music-track.type';

export interface DownloadItem extends MusicTrack {
    error?: string;
    status: DownloadStatus;
    progress?: number;
}
