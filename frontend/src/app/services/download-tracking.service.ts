import { inject, Injectable, signal } from '@angular/core';
import { HttpClient } from '@angular/common/http';
import { Subject } from 'rxjs';
import { MusicTrack } from '@shared/models/music-track.type';
import { DownloadStatus } from '@app/services/models/download-status.enum';
import { downloadItemToMusicTrack } from '@app/services/utils/download-item-to-music-track.util';
import { ServerEventType } from '@app/services/models/server-event-type.enum';
import { MessageLevel } from '@app/services/models/message-level.enum';
import { type DownloadItem } from '@app/services/models/download-item.type';
import { type OperationProgress } from '@app/services/models/operation-progress.type';
import { OperationStatus } from '@app/services/models/operation-status.enum';
import { type ServerEvent } from '@app/services/models/server-event.type';
import { operationsEqual } from '@app/services/utils/operations-equal.util';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { WebSocketService } from './websocket.service';

@Injectable({ providedIn: 'root' })
export class DownloadTrackingService {
    private readonly _http = inject(HttpClient);
    private readonly _wsService = inject(WebSocketService);
    private readonly _trackDownloaded = new Subject<MusicTrack>();

    private readonly _errors = signal<string[]>([]);
    private readonly _operationTimers = new Map<string, ReturnType<typeof setTimeout>>();
    private readonly _pendingOperations = new Map<string, OperationProgress>();
    private _operationFrame: number | null = null;

    public readonly activeDownloads = signal<DownloadItem[]>([]);
    public readonly activeOperations = signal<OperationProgress[]>([]);
    public readonly errors = this._errors.asReadonly();
    public readonly syncingUrls = signal<string[]>([]);
    public readonly trackDownloaded$ = this._trackDownloaded.asObservable();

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
        this._wsService.connect<ServerEvent>('/api/download/events')
            .pipe(takeUntilDestroyed())
            .subscribe({
                next: (serverEvent) => this.handleServerEvent(serverEvent),
                error: (err) => console.error('Download tracking WebSocket error:', err),
            });
    }

    private handleServerEvent(event: ServerEvent) {
        switch (event.type) {
            case ServerEventType.TrackUpdate:
                this.handleTrackUpdate(event.item);
                break;
            case ServerEventType.OperationProgress:
                this.handleOperationProgress(event.operation);
                break;
            case ServerEventType.SyncStarted:
                this.syncingUrls.set([...this.syncingUrls().filter(u => u !== event.url), event.url]);
                break;
            case ServerEventType.SyncFinished:
                if (event.url) this.syncingUrls.set(this.syncingUrls().filter(u => u !== event.url));
                else this.fetchSyncingUrls();
                break;
            case ServerEventType.Message:
                if (event.level === MessageLevel.Error) this.addError(event.message);
                break;
            case ServerEventType.Error:
                this.addError(event.message);
                break;
        }
    }

    private handleOperationProgress(operation: OperationProgress) {
        const existingTimer = this._operationTimers.get(operation.id);

        if (existingTimer) {
            clearTimeout(existingTimer);
            this._operationTimers.delete(operation.id);
        }

        if (operation.status === OperationStatus.Done || operation.status === OperationStatus.Failed) {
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
                    continue;
                }

                if (!operationsEqual(next[index], operation)) {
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
            if (operationsEqual(ops[index], operation)) return ops;
            const updated = [...ops];
            updated[index] = operation;
            return updated;
        });
    }

    private handleTrackUpdate(item: DownloadItem) {
        switch (item.status) {
            case DownloadStatus.Finished:
                this.activeDownloads.update(downloads => downloads.filter(d => d.id !== item.id));
                this._trackDownloaded.next(downloadItemToMusicTrack(item));
                break;
            case DownloadStatus.Failed:
                this.activeDownloads.update(downloads => downloads.filter(d => d.id !== item.id));
                this.addError(`Failed to download "${item.artist} - ${item.title}": ${item.error || 'Unknown error'}`);
                break;
            default:
                this.updateActiveDownloads(item);
        }
    }

    private updateActiveDownloads(item: DownloadItem) {
        this.activeDownloads.update(downloads => {
            const index = downloads.findIndex(d => d.id === item.id);

            if (item.status === DownloadStatus.Canceled) {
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

    public getActiveOperation(ids: readonly string[]): OperationProgress | undefined {
        const operations = ids.map((id) => this.getOperation(id));
        return operations.find((op) => !!op && op.status === OperationStatus.Running) ?? operations.find((op) => !!op);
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
