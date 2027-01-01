import { DestroyRef, inject, Injectable, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { finalize } from 'rxjs';
import { AdbService } from './adb.service';
import { NotificationService } from '@app/services/notifications/notification.service';
import { DownloadTrackingService } from '@app/services/downloads/download-tracking.service';
import { OperationProgress } from '@shared/models/operation-progress.type';
import { OperationStatus } from '@shared/models/operation-status.enum';
import { LibrarySyncService } from '@app/services/library-sync/library-sync.service';
import { LibrarySyncRunnerService } from '@app/services/library-sync/library-sync-runner.service';
import { SyncOutcomeStatus } from '@app/services/library-sync/models/sync-outcome-status.enum';
import { OperationId } from '@shared/models/operation-id.enum';
import { MusicLibraryState } from '@app/services/library/music-library.state';
import { ConfirmDialogService } from '@shared/components/dialogs/confirm/confirm-dialog.service';
import { updateSet } from '@shared/utils/update-set.util';
import { logError } from '@shared/utils/log-error.util';

@Injectable()
export class AdbDeviceActionsService {
    private readonly _api = inject(AdbService);
    private readonly _librarySync = inject(LibrarySyncService);
    private readonly _syncRunner = inject(LibrarySyncRunnerService);
    private readonly _notification = inject(NotificationService);
    private readonly _confirm = inject(ConfirmDialogService);
    private readonly _tracksState = inject(MusicLibraryState);
    private readonly _tracking = inject(DownloadTrackingService);
    private readonly _destroyRef = inject(DestroyRef);

    public readonly syncingDevices = signal<ReadonlySet<string>>(new Set());

    private toggleSyncing(deviceId: string, isSyncing: boolean) {
        this.syncingDevices.update((set) => updateSet(set, deviceId, isSyncing));
    }

    private refreshTracks() {
        this._tracksState
            .refresh()
            .pipe(takeUntilDestroyed(this._destroyRef))
            .subscribe({
                error: logError('Failed to refresh tracks'),
            });
    }

    private confirmMirror(deviceId: string): Promise<boolean> {
        return this._confirm.open(
            {
                title: 'Replace local library?',
                message: `Replace local library with tracks from ${deviceId}?\nLocal tracks not present on the player will be permanently deleted.`,
                confirmLabel: 'Replace library',
                icon: 'sync_alt',
                danger: true,
            },
            '480px',
        );
    }

    public getDeviceOperation(deviceId: string): OperationProgress | undefined {
        return this._tracking.getActiveOperation([
            `${OperationId.AdbPullPrefix}${deviceId}`,
            `${OperationId.AdbLibrarySyncPrefix}${deviceId}`,
        ]);
    }

    public isSyncing(deviceId: string): boolean {
        return (
            this.syncingDevices().has(deviceId) ||
            this.getDeviceOperation(deviceId)?.status === OperationStatus.Running
        );
    }

    public async syncDevice(deviceId: string): Promise<void> {
        if (this.isSyncing(deviceId)) {
            return;
        }

        this.toggleSyncing(deviceId, true);

        try {
            const outcome = await this._syncRunner.run({
                plan: this._librarySync.planDeviceSync(deviceId),
                apply: (resolutions) =>
                    this._librarySync.applyDeviceSync(deviceId, { resolutions }),
                peerFallback: deviceId,
                successFallback: `Device ${deviceId} synced successfully`,
                conflictFallback: (count) => `Sync completed with ${count} unresolved conflict(s)`,
            });

            if (outcome && outcome.status !== SyncOutcomeStatus.Conflicts) {
                this.refreshTracks();
            }
        } catch (err) {
            console.error(`Failed to sync device ${deviceId}:`, err);
        } finally {
            this.toggleSyncing(deviceId, false);
        }
    }

    public async pullFromDevice(deviceId: string, mirror: boolean): Promise<void> {
        if (this.isSyncing(deviceId)) return;
        if (mirror && !(await this.confirmMirror(deviceId))) return;
        if (this.isSyncing(deviceId)) return;

        this.toggleSyncing(deviceId, true);

        this._api
            .pullFromDevice(deviceId, mirror)
            .pipe(
                finalize(() => this.toggleSyncing(deviceId, false)),
                takeUntilDestroyed(this._destroyRef),
            )
            .subscribe({
                next: (res) => {
                    const msg = mirror
                        ? `Mirrored from ${deviceId}: ${res.pulled} imported, ${res.deleted} deleted`
                        : `Imported ${res.pulled} tracks from ${deviceId}`;

                    if (res.failed === 0) {
                        this._notification.success(msg);
                    } else {
                        this._notification.error(`${msg} (${res.failed} failed)`);
                    }

                    this.refreshTracks();
                },
                error: logError(`Failed to pull from device ${deviceId}`),
            });
    }
}
