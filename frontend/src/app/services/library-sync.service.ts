import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom, Observable } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { withNotification } from '@shared/utils/notification.utils';
import {
    LibrarySyncConflictsDialogComponent,
    LibrarySyncConflictsDialogData,
} from '@shared/components/library-sync-conflicts-dialog/library-sync-conflicts-dialog.component';

export type SyncRelation = 'localNewer' | 'remoteNewer' | 'same' | 'diverged' | 'unknown';

export type ConflictReason = 'bothModified' | 'bothAdded' | 'deleteVsModify' | 'modifyVsDelete';

export type Resolution = 'local' | 'remote' | 'skip';

export type SyncOutcomeStatus = 'applied' | 'conflicts';

export interface ManifestEntry {
    key: string;
    artist: string;
    title: string;
    relPath: string;
    size: number;
    updatedAt: number;
}

export interface ConflictDto {
    key: string;
    artist: string;
    title: string;
    reason: ConflictReason;
    local: ManifestEntry | null;
    remote: ManifestEntry | null;
}

export interface SyncPlanDto {
    peerId: string;
    peerName: string;
    relation: SyncRelation;
    hasBase: boolean;
    localTracks: number;
    remoteTracks: number;
    toLocalWrite: number;
    toLocalDelete: number;
    toRemoteWrite: number;
    toRemoteDelete: number;
    conflicts: ConflictDto[];
}

export interface SyncApplyRequest {
    resolutions: Record<string, Resolution>;
}

export interface SyncOutcomeDto {
    status: SyncOutcomeStatus;
    pulled: number;
    deletedLocal: number;
    pushed: number;
    deletedRemote: number;
    conflicts: ConflictDto[];
    message: string;
}

export interface GitStatusDto {
    enabled: boolean;
    remoteUrl: string;
    branch: string;
    repoInitialized: boolean;
    lfsAvailable: boolean;
}

export interface PeerStatusDto {
    deviceId: string;
    name: string;
    kind: string;
    tracks: number;
    relation: SyncRelation;
    updatedAt: number;
    lastSyncedAt: number;
}

export interface LibrarySyncStatus {
    deviceId: string;
    deviceName: string;
    clock: Record<string, number>;
    localTracks: number;
    invalidTracks: number;
    git: GitStatusDto;
    peers: PeerStatusDto[];
}

export interface SshKeyInfo {
    exists: boolean;
    publicKey: string | null;
    fingerprint: string | null;
}

export interface TrustHostRequest {
    host: string;
    port: number;
    fingerprint: string;
    replace: boolean;
}

export interface GitConnectionTestRequest {
    remoteUrl: string;
    sshAuthMode: string;
    username: string;
    password: string;
}

export interface GitConnectionTestResult {
    status: 'ok' | 'hostKeyRequired' | 'hostKeyMismatch' | 'error';
    message: string;
    host?: string;
    port?: number;
    keyType?: string;
    fingerprint?: string;
    expectedFingerprint?: string;
}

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
