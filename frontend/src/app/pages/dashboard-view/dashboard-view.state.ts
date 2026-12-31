import { computed, inject, Injectable, signal } from '@angular/core';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { NotificationService } from '@app/services/notification.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { LoadingService } from '@app/services/loading.service';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { FileSizePipe } from '@shared/pipes/file-size.pipe';
import { ActivityDay } from '@app/pages/dashboard-view/models/activity-day.type';
import { DeletedTrack } from '@app/pages/dashboard-view/models/deleted-track.type';
import { FormatItem } from '@app/pages/dashboard-view/models/format-item.type';
import { LibraryStats } from '@app/pages/dashboard-view/models/library-stats.type';
import { DashboardViewService } from './dashboard-view.service';
import { FORMATS_CONFIG } from '@app/pages/dashboard-view/utils/formats-config.util';
import { bucketTimestampsByDays } from '@app/pages/dashboard-view/utils/bucket-timestamps-by-days.util';

@Injectable({ providedIn: 'root' })
export class DashboardViewState {
    private readonly _api = inject(DashboardViewService);
    private readonly _musicState = inject(MusicTracksViewState);
    private readonly _notification = inject(NotificationService);
    private readonly _tracking = inject(DownloadTrackingService);
    private readonly _fileSize = new FileSizePipe();
    private readonly _libraryBytes = computed<number>(() =>
        this._musicState.tracks().reduce((acc, t) => acc + (t.size || 0), 0)
    );

    public readonly serverStats = signal<LibraryStats | null>(null);
    public readonly loading = inject(LoadingService).isLoading;

    public readonly recentDeleted = computed<DeletedTrack[]>(() => this.serverStats()?.recentDeleted ?? []);
    public readonly deletedCount = computed<number>(() => this.serverStats()?.totalDeleted ?? 0);
    public readonly deletedBytes = computed<number>(() => this.serverStats()?.totalDeletedBytes ?? 0);

    public readonly totalTracks = computed<string>(() => this._musicState.tracks().length.toString());
    public readonly totalSize = computed<string>(() => this._fileSize.transform(this._libraryBytes()));
    public readonly totalDownloaded = computed<string>(() => {
        const count = this.serverStats()?.totalDownloaded ?? this._musicState.tracks().length;
        return count.toString();
    });
    public readonly totalDownloadedBytes = computed<string>(() => {
        const bytes = this.serverStats()?.totalDownloadedBytes ?? this._libraryBytes();
        return this._fileSize.transform(bytes);
    });
    public readonly deletedTracks = computed<string>(() => this.deletedCount().toString());
    public readonly spaceRecovered = computed<string>(() => this._fileSize.transform(this.deletedBytes()));
    public readonly activeQueue = computed<string>(() => this._tracking.activeDownloads().length.toString());

    public readonly formatBreakdown = computed<FormatItem[]>(() => {
        const tracks = this._musicState.tracks();
        if (tracks.length === 0) return [];

        const buckets = new Map<AudioFormat, { count: number; sizeBytes: number }>();

        for (const track of tracks) {
            const fmt = track.format || AudioFormat.UNKNOWN;
            const prev = buckets.get(fmt);

            if (prev) {
                prev.count++;
                prev.sizeBytes += track.size || 0;
            } else {
                buckets.set(fmt, { count: 1, sizeBytes: track.size || 0 });
            }
        }

        return FORMATS_CONFIG.flatMap((config) => {
            const bucket = buckets.get(config.format);
            if (!bucket) return [];
            return [{
                format: config.format,
                color: config.color,
                count: bucket.count,
                percentage: (bucket.count / tracks.length) * 100,
                sizeBytes: bucket.sizeBytes,
            }];
        }).sort((a, b) => b.count - a.count);
    });

    public readonly activityData = computed<ActivityDay[]>(() => {
        const tracks = this._musicState.tracks();
        const deleted = this.recentDeleted();

        const now = new Date();
        now.setHours(0, 0, 0, 0);

        const downloadCounts = bucketTimestampsByDays(tracks.map(t => t.createdAt), now);
        const deleteCounts = bucketTimestampsByDays(deleted.map(d => d.deletedAt), now);

        const max = Math.max(...downloadCounts, ...deleteCounts, 1);

        return downloadCounts.map((dlCount, i) => {
            const delCount = deleteCounts[i] ?? 0;
            const date = new Date(now.getTime() - (6 - i) * 86400000);
            return {
                label: date.toLocaleDateString('en-US', { weekday: 'short' }),
                downloadCount: dlCount,
                deleteCount: delCount,
                downloadHeightPercent: dlCount > 0 ? (dlCount / max) * 100 : 0,
                deleteHeightPercent: delCount > 0 ? (delCount / max) * 100 : 0,
            };
        });
    });

    public loadStats() {
        this._api.getStats().subscribe({
            next: this.serverStats.set,
            error: (err) => this._notification.error(parseErrorMessage(err, 'Failed to load dashboard statistics')),
        });
    }

    public clearDeletedHistory() {
        this._api.clearDeletedHistory().subscribe({
            next: () => {
                this.loadStats();
                this._notification.success('Deleted tracks history cleared');
            },
            error: (err) => this._notification.error(parseErrorMessage(err, 'Failed to clear deleted tracks history')),
        });
    }
}
