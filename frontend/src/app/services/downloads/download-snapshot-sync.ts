import { HttpClient } from '@angular/common/http';
import { type WritableSignal } from '@angular/core';
import { type DownloadItem } from '@shared/models/download-item.type';
import { mergeSyncingSnapshot } from './utils/merge-syncing-snapshot.util';

export class DownloadSnapshotSync {
    private _queueEventsVersion = 0;
    private _syncingRequestId = 0;
    private readonly _syncingOverlay = new Map<string, boolean>();

    constructor(
        private readonly _http: HttpClient,
        private readonly _activeDownloads: WritableSignal<DownloadItem[]>,
        private readonly _syncingUrls: WritableSignal<string[]>,
    ) {
    }

    public loadQueue(): void {
        const version = this._queueEventsVersion;

        this._http.get<DownloadItem[]>('/download/queue').subscribe({
            next: (items) => {
                if (version !== this._queueEventsVersion) return;
                this._activeDownloads.set(items);
            },
            error: (err) => console.error('Failed to sync active downloads:', err),
        });
    }

    public loadSyncing(): void {
        const requestId = ++this._syncingRequestId;
        this._syncingOverlay.clear();

        this._http.get<string[]>('/download/syncing').subscribe({
            next: (urls) => {
                if (requestId !== this._syncingRequestId) return;
                this._syncingUrls.set(mergeSyncingSnapshot(urls, this._syncingOverlay));
            },
            error: (err) => console.error('Failed to sync active sync processes:', err),
        });
    }

    public markQueueEvent(): void {
        this._queueEventsVersion++;
    }

    public syncStarted(url: string): void {
        this._syncingOverlay.set(url, true);
        this._syncingUrls.set([...this._syncingUrls().filter((u) => u !== url), url]);
    }

    public syncFinished(url: string | null): void {
        if (!url) {
            this.loadSyncing();
            return;
        }

        this._syncingOverlay.set(url, false);
        this._syncingUrls.set(this._syncingUrls().filter((u) => u !== url));
    }
}
