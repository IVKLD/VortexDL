import { inject, Injectable, signal } from '@angular/core';
import {HttpClient} from '@angular/common/http';
import {MusicTracksViewState} from '../pages/music-tracks-view/music-tracks-view.state';
import {AudioFormat, MusicTrack} from '@shared/models/music-track.model';
import {takeUntilDestroyed} from '@angular/core/rxjs-interop';
import {WebSocketService} from './websocket.service';

export enum DownloadStatus {
    Queued = 'queued',
    Downloading = 'downloading',
    Finished = 'finished',
    Failed = 'failed',
    Canceled = 'canceled',
}

export interface DownloadItem extends MusicTrack {
    error?: string;
    status: DownloadStatus;
    progress?: number;
}

export interface OperationProgress {
    id: string;
    label: string;
    phase: string;
    current: number;
    total: number | null;
    done: boolean;
    error: string | null;
}

export enum ServerEventType {
    TrackUpdate = 'trackupdate',
    SyncStarted = 'syncstarted',
    SyncFinished = 'syncfinished',
    OperationProgress = 'operationprogress',
    Error = 'error',
    Message = 'message',
}

export type ServerEvent =
    | { type: ServerEventType.TrackUpdate; item: DownloadItem }
    | { type: ServerEventType.SyncStarted; url: string }
    | { type: ServerEventType.SyncFinished; url: string | null }
    | { type: ServerEventType.OperationProgress; operation: OperationProgress }
    | { type: ServerEventType.Error; message: string }
    | { type: ServerEventType.Message; message: string; level: string };

@Injectable({
    providedIn: 'root',
})
export class DownloadTrackingService {
    private readonly _http = inject(HttpClient);
    private readonly _musicState = inject(MusicTracksViewState);
    private readonly _wsService = inject(WebSocketService);

    private readonly _errors = signal<string[]>([]);
    private readonly _operationTimers = new Map<string, ReturnType<typeof setTimeout>>();
    private readonly _pendingOperations = new Map<string, OperationProgress>();
    private _operationFrame: number | null = null;

    public readonly activeDownloads = signal<DownloadItem[]>([]);
    public readonly activeOperations = signal<OperationProgress[]>([]);
    public readonly errors = this._errors.asReadonly();

    public readonly syncingUrls = signal<string[]>([]);

    constructor() {
        this.syncActiveDownloads();
        this.fetchSyncingUrls();
        this.initializeWebSocket();
    }

    private syncActiveDownloads() {
        this._http.get<DownloadItem[]>('/download/queue').subscribe({
            next: this.activeDownloads.set,
            error: (err) => console.error('Failed to sync active downloads:', err),
        });
    }

    private fetchSyncingUrls() {
        this._http.get<string[]>('/download/syncing').subscribe({
            next: this.syncingUrls.set,
            error: (err) => console.error('Failed to sync active sync processes:', err),
        });
    }

    private initializeWebSocket() {
        this._wsService
            .connect<ServerEvent>('/api/download/events')
            .pipe(takeUntilDestroyed())
            .subscribe({
                next: (serverEvent) => this.handleServerEvent(serverEvent),
                error: (err) => console.error('Download tracking WebSocket error:', err),
            });
    }

    private handleServerEvent(event: ServerEvent) {
        if (event.type === ServerEventType.TrackUpdate) {
            this.handleTrackUpdate(event.item);
            return;
        }

        if (event.type === ServerEventType.OperationProgress) {
            this.handleOperationProgress(event.operation);
            return;
        }

        if (event.type === ServerEventType.SyncStarted) {
            this.syncingUrls.set([...this.syncingUrls().filter(u => u !== event.url), event.url]);
            return;
        }

        if (event.type === ServerEventType.SyncFinished) {
            if (event.url) {
                this.syncingUrls.set(this.syncingUrls().filter(u => u !== event.url));
            } else {
                this.fetchSyncingUrls();
            }
            return;
        }

        if (event.type === ServerEventType.Message) {
            if (event.level === 'error') this.addError(event.message);
            return;
        }

        if (event.type === ServerEventType.Error) {
            this.addError(event.message);
            return;
        }
    }

    private handleOperationProgress(operation: OperationProgress) {
        const existingTimer = this._operationTimers.get(operation.id);
        if (existingTimer) {
            clearTimeout(existingTimer);
            this._operationTimers.delete(operation.id);
        }

        if (operation.done) {
            this._pendingOperations.delete(operation.id);
            this.applyOperation(operation);

            const delay = operation.error ? 5000 : 2500;
            const timer = setTimeout(() => {
                this._operationTimers.delete(operation.id);
                this.activeOperations.update((ops) => ops.filter((o) => o.id !== operation.id));
            }, delay);
            this._operationTimers.set(operation.id, timer);
            return;
        }

        this._pendingOperations.set(operation.id, operation);
        this.scheduleOperationFlush();
    }

    private scheduleOperationFlush() {
        if (this._operationFrame !== null) return;

        if (typeof requestAnimationFrame !== 'function') {
            this.flushPendingOperations();
            return;
        }

        this._operationFrame = requestAnimationFrame(() => {
            this._operationFrame = null;
            this.flushPendingOperations();
        });
    }

    private flushPendingOperations() {
        if (this._pendingOperations.size === 0) return;

        const pending = [...this._pendingOperations.values()];
        this._pendingOperations.clear();

        this.activeOperations.update((ops) => {
            let next = ops;
            for (const operation of pending) {
                const index = next.findIndex((o) => o.id === operation.id);
                if (index === -1) {
                    next = [...next, operation];
                } else if (!this.operationsEqual(next[index], operation)) {
                    next = [...next];
                    next[index] = operation;
                }
            }
            return next;
        });
    }

    private applyOperation(operation: OperationProgress) {
        this.activeOperations.update((ops) => {
            const index = ops.findIndex((o) => o.id === operation.id);
            if (index === -1) return [...ops, operation];
            if (this.operationsEqual(ops[index], operation)) return ops;
            const updated = [...ops];
            updated[index] = operation;
            return updated;
        });
    }

    private operationsEqual(a: OperationProgress | undefined, b: OperationProgress): boolean {
        return (
            !!a &&
            a.id === b.id &&
            a.label === b.label &&
            a.phase === b.phase &&
            a.current === b.current &&
            a.total === b.total &&
            a.done === b.done &&
            a.error === b.error
        );
    }

    private handleTrackUpdate(item: DownloadItem) {
        if (item.status === DownloadStatus.Finished) {
            this.activeDownloads.update(downloads => downloads.filter(d => d.id !== item.id));

            this._musicState.addTrack({
                id: item.id,
                artist: item.artist,
                title: item.title,
                format: item.format || AudioFormat.MP3,
                artworkUrl: item.artworkUrl || undefined,
                sourceUrl: item.sourceUrl || undefined,
                createdAt: item.createdAt || 0,
                size: item.size || 0,
            });
        } else if (item.status === DownloadStatus.Failed) {
            this.activeDownloads.update(downloads => downloads.filter(d => d.id !== item.id));
            this.addError(`Failed to download "${item.artist} - ${item.title}": ${item.error || 'Unknown error'}`);
        } else {
            this.updateActiveDownloads(item);
        }
    }

    private updateActiveDownloads(item: DownloadItem) {
        this.activeDownloads.update(downloads => {
            const index = downloads.findIndex(d => d.id === item.id);

            if (
                item.status === DownloadStatus.Canceled ||
                item.status === DownloadStatus.Failed ||
                item.status === DownloadStatus.Finished
            ) {
                return downloads.filter(d => d.id !== item.id);
            }

            if (index !== -1) {
                const updated = [...downloads];
                updated[index] = { ...updated[index], ...item };
                return updated;
            }

            return [...downloads, item];
        });
    }

    private addError(message: string) {
        this._errors.update(prev => prev.includes(message) ? prev : [message, ...prev].slice(0, 5));
    }

    public removeFromQueue(id: number) {
        this._http.delete<void>(`/download/queue/${id}`).subscribe({
            next: () => this.activeDownloads.update(items => items.filter(i => i.id !== id)),
            error: (err) => {
                console.error('Failed to remove from queue:', err);
                this.addError('Failed to remove track from queue.');
            },
        });
    }

    public getOperation(id: string): OperationProgress | undefined {
        return this.activeOperations().find((o) => o.id === id);
    }

    public dismissOperation(id: string) {
        const timer = this._operationTimers.get(id);
        if (timer) {
            clearTimeout(timer);
            this._operationTimers.delete(id);
        }
        this._pendingOperations.delete(id);
        if (this._pendingOperations.size === 0 && this._operationFrame !== null) {
            cancelAnimationFrame(this._operationFrame);
            this._operationFrame = null;
        }
        this.activeOperations.update((ops) => ops.filter((o) => o.id !== id));
    }

    public clearError() {
        this._errors.set([]);
    }
}
