import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom } from 'rxjs';
import { type ConflictDto } from '@app/services/library-sync/models/conflict-dto.type';
import { type GitConnectionTestResult } from '@app/services/library-sync/models/git-connection-test-result.type';
import { type Resolution } from '@shared/models/resolution.enum';
import { GitConnectionTestStatus } from '@app/services/library-sync/models/git-connection-test-status.enum';
import { SshHostKeyDialogMode } from '@shared/components/dialogs/ssh-host-key/models/ssh-host-key-dialog-mode.enum';
import { ConfirmDialogService } from '@shared/components/dialogs/confirm/confirm-dialog.service';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { SshHostKeyDialogComponent } from '@shared/components/dialogs/ssh-host-key/ssh-host-key-dialog.component';
import { type SshHostKeyDialogData } from '@shared/components/dialogs/ssh-host-key/models/ssh-host-key-dialog-data.type';
import { LibrarySyncConflictsDialogComponent } from '@shared/components/library-sync-conflicts-dialog/library-sync-conflicts-dialog.component';
import { LibrarySyncConflictsDialogData } from '@shared/components/library-sync-conflicts-dialog/models/library-sync-conflicts-dialog-data.type';
import { DialogResult } from '@shared/models/dialog-result.enum';

@Injectable({ providedIn: 'root' })
export class LibrarySyncDialogsService {
    private readonly _dialog = inject(MatDialog);
    private readonly _confirm = inject(ConfirmDialogService);

    public confirm(data: ConfirmDialogData): Promise<boolean> {
        return this._confirm.open(data, '480px');
    }

    public async confirmHostKey(result: GitConnectionTestResult): Promise<boolean> {
        const data: SshHostKeyDialogData = {
            mode: result.status === GitConnectionTestStatus.HostKeyMismatch
                ? SshHostKeyDialogMode.Mismatch
                : SshHostKeyDialogMode.New,
            host: result.host ?? '',
            port: result.port ?? 22,
            keyType: result.keyType ?? 'unknown',
            fingerprint: result.fingerprint ?? '',
            expectedFingerprint: result.expectedFingerprint,
        };
        const dialogRef = this._dialog.open<SshHostKeyDialogComponent, SshHostKeyDialogData, DialogResult>(
            SshHostKeyDialogComponent,
            { data, width: '600px', maxWidth: '95vw', maxHeight: '90vh' }
        );
        return (await firstValueFrom(dialogRef.afterClosed())) === DialogResult.Confirmed;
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
