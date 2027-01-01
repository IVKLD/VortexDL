import { HttpClient } from '@angular/common/http';
import { type WritableSignal } from '@angular/core';
import { type DownloadItem } from '@shared/models/download-item.type';
import { mergeSyncingSnapshot } from './utils/merge-syncing-snapshot.util';
import { logError } from '@shared/utils/log-error.util';
import { Subscription } from 'rxjs';

export class DownloadSnapshotSync {
    private readonly _syncingOverlay = new Map<string, boolean>();
    private _queueSub?: Subscription;
    private _syncingSub?: Subscription;

    constructor(
        private readonly _http: HttpClient,
        private readonly _activeDownloads: WritableSignal<DownloadItem[]>,
        private readonly _syncingUrls: WritableSignal<string[]>,
    ) {
    }

    public loadQueue(): void {
        this._queueSub?.unsubscribe();
        this._queueSub = this._http.get<DownloadItem[]>('/download/queue').subscribe({
            next: (items) => this._activeDownloads.set(items),
            error: logError('Failed to sync active downloads'),
        });
    }

    public loadSyncing(): void {
        this._syncingSub?.unsubscribe();
        this._syncingOverlay.clear();

        this._syncingSub = this._http.get<string[]>('/download/syncing').subscribe({
            next: (urls) => this._syncingUrls.set(mergeSyncingSnapshot(urls, this._syncingOverlay)),
            error: logError('Failed to sync active sync processes'),
        });
    }

    public markQueueEvent(): void {
        this._queueSub?.unsubscribe();
        this._queueSub = undefined;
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
