import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { Observable } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';
import { type GitConnectionTestRequest } from '@app/services/library-sync/models/git-connection-test-request.type';
import { type GitConnectionTestResult } from '@app/services/library-sync/models/git-connection-test-result.type';
import { type LibrarySyncStatus } from '@app/services/library-sync/models/library-sync-status.type';
import { type SshKeyInfo } from '@app/services/library-sync/models/ssh-key-info.type';
import { type SyncApplyRequest } from '@app/services/library-sync/models/sync-apply-request.type';
import { type SyncOutcomeDto } from '@app/services/library-sync/models/sync-outcome-dto.type';
import { type SyncPlanDto } from '@app/services/library-sync/models/sync-plan-dto.type';
import { type TrustHostRequest } from '@app/services/library-sync/models/trust-host-request.type';

@Injectable({ providedIn: 'root' })
export class LibrarySyncService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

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
        return this._http.get<SshKeyInfo>('/library-sync/ssh/key').pipe(
            withNotification(this._notification, null, 'Failed to load SSH key')
        );
    }

    public generateSshKey(regenerate = false): Observable<SshKeyInfo> {
        return this._http.post<SshKeyInfo>('/library-sync/ssh/key', { regenerate }).pipe(
            withNotification(
                this._notification,
                regenerate ? 'New SSH key generated' : 'SSH key generated',
                'Failed to generate SSH key'
            )
        );
    }

    public trustSshHost(request: TrustHostRequest): Observable<void> {
        return this._http.post<void>('/library-sync/ssh/trust', request).pipe(
            withNotification(this._notification, null, 'Failed to trust SSH host')
        );
    }

    public testConnection(request: GitConnectionTestRequest): Observable<GitConnectionTestResult> {
        return this._http.post<GitConnectionTestResult>('/library-sync/test', request).pipe(
            withNotification(this._notification, null, 'Connection test failed')
        );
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
}
