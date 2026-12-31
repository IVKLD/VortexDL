import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom, Observable } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { withNotification } from '@shared/utils/with-notification.util';
import { LibrarySyncConflictsDialogComponent } from '@shared/components/library-sync-conflicts-dialog/library-sync-conflicts-dialog.component';
import { LibrarySyncConflictsDialogData } from '@shared/components/library-sync-conflicts-dialog/models/library-sync-conflicts-dialog-data.type';

import { type ConflictDto } from '@app/services/models/conflict-dto.type';
import { type GitConnectionTestRequest } from '@app/services/models/git-connection-test-request.type';
import { type GitConnectionTestResult } from '@app/services/models/git-connection-test-result.type';
import { type LibrarySyncStatus } from '@app/services/models/library-sync-status.type';
import { type Resolution } from '@app/services/models/resolution.type';
import { type SshKeyInfo } from '@app/services/models/ssh-key-info.type';
import { type SyncApplyRequest } from '@app/services/models/sync-apply-request.type';
import { type SyncOutcomeDto } from '@app/services/models/sync-outcome-dto.type';
import { type SyncPlanDto } from '@app/services/models/sync-plan-dto.type';
import { type TrustHostRequest } from '@app/services/models/trust-host-request.type';

@Injectable({ providedIn: 'root' })
export class LibrarySyncService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);
    private readonly _dialog = inject(MatDialog);

    public getStatus(): Observable<LibrarySyncStatus> {
        return this._http.get<LibrarySyncStatus>('/library-sync/status').pipe(
            withNotification(this._notification, null, 'Failed to load library sync status')
        );
    }

    public planGit(): Observable<SyncPlanDto> {
        return this._http.post<SyncPlanDto>('/library-sync/git/plan', null).pipe(
            withNotification(this._notification, null, 'Failed to plan Git library synchronization')
        );
    }

    public applyGit(request: SyncApplyRequest): Observable<SyncOutcomeDto> {
        return this._http.post<SyncOutcomeDto>('/library-sync/git/apply', request).pipe(
            withNotification(this._notification, null, 'Failed to apply Git library synchronization')
        );
    }

    public getSshKey(): Observable<SshKeyInfo> {
        return this._http.get<SshKeyInfo>('/library-sync/ssh/key');
    }

    public generateSshKey(regenerate = false): Observable<SshKeyInfo> {
        return this._http.post<SshKeyInfo>('/library-sync/ssh/key', { regenerate });
    }

    public trustSshHost(request: TrustHostRequest): Observable<void> {
        return this._http.post<void>('/library-sync/ssh/trust', request);
    }

    public testConnection(request: GitConnectionTestRequest): Observable<GitConnectionTestResult> {
        return this._http.post<GitConnectionTestResult>('/library-sync/test', request);
    }

    public planDeviceSync(deviceId: string): Observable<SyncPlanDto> {
        return this._http.post<SyncPlanDto>(`/devices/${deviceId}/sync/plan`, null).pipe(
            withNotification(this._notification, null, `Failed to plan sync for device ${deviceId}`)
        );
    }

    public applyDeviceSync(deviceId: string, request: SyncApplyRequest): Observable<SyncOutcomeDto> {
        return this._http.post<SyncOutcomeDto>(`/devices/${deviceId}/sync/apply`, request).pipe(
            withNotification(this._notification, null, `Failed to sync device ${deviceId}`)
        );
    }

    public async resolveConflicts(
        conflicts: ConflictDto[],
        peerName: string,
        localDeviceName?: string
    ): Promise<Record<string, Resolution> | undefined> {
        const data: LibrarySyncConflictsDialogData = {
            conflicts,
            peerName,
            localDeviceName,
        };
        const dialogRef = this._dialog.open<
            LibrarySyncConflictsDialogComponent,
            LibrarySyncConflictsDialogData,
            Record<string, Resolution>
        >(LibrarySyncConflictsDialogComponent, {
            data,
            width: '760px',
            maxWidth: '95vw',
            maxHeight: '90vh',
        });

        return firstValueFrom(dialogRef.afterClosed());
    }
}
