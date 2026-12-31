import { DeletedTrack } from '@app/pages/dashboard-view/models/deleted-track.type';

export type LibraryStats = {
    totalTracks: number;
    totalSize: number;
    totalDownloaded: number;
    totalDownloadedBytes: number;
    totalDeleted: number;
    totalDeletedBytes: number;
    recentDeleted: DeletedTrack[];
};
