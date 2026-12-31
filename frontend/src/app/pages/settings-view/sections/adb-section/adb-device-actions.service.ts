import { DestroyRef, inject, Injectable, signal } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { finalize, firstValueFrom } from 'rxjs';
import { AdbService } from './adb.service';
import { NotificationService } from '@app/services/notification.service';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { OperationProgress } from '@app/services/models/operation-progress.type';
import { OperationStatus } from '@app/services/models/operation-status.enum';
import { LibrarySyncService } from '@app/services/library-sync.service';
import { LibrarySyncRunnerService } from '@app/services/library-sync-runner.service';
import { SyncOutcomeStatus } from '@app/services/models/sync-outcome-status.enum';
import { OperationId } from '@shared/models/operation-id.enum';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { ConfirmDialogComponent } from '@shared/components/dialogs/confirm/confirm-dialog.component';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { updateSet } from '@shared/utils/update-set.util';
import { DialogResult } from '@shared/models/dialog-result.enum';

@Injectable()
export class AdbDeviceActionsService {
    private readonly _api = inject(AdbService);
    private readonly _librarySync = inject(LibrarySyncService);
    private readonly _syncRunner = inject(LibrarySyncRunnerService);
    private readonly _notification = inject(NotificationService);
    private readonly _dialog = inject(MatDialog);
    private readonly _tracksState = inject(MusicTracksViewState);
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
            .subscribe();
    }

    private async confirmMirror(deviceId: string): Promise<boolean> {
        const ref = this._dialog.open<ConfirmDialogComponent, ConfirmDialogData, DialogResult>(
            ConfirmDialogComponent,
            {
                data: {
                    title: 'Replace local library?',
                    message: `Replace local library with tracks from ${deviceId}?\nLocal tracks not present on the player will be permanently deleted.`,
                    confirmLabel: 'Replace library',
                    icon: 'sync_alt',
                    danger: true,
                },
                width: '480px',
                maxWidth: '95vw',
            },
        );

        return (await firstValueFrom(ref.afterClosed())) === DialogResult.Confirmed;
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
        if (mirror && !(await this.confirmMirror(deviceId))) return;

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
                error: (err) => {
                    console.error(`Failed to pull from device ${deviceId}:`, err);
                    this._notification.error(`Failed to import from ${deviceId}`);
                },
            });
    }
}
