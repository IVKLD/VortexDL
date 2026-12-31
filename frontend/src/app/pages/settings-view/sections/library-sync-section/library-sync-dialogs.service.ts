import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom } from 'rxjs';
import { type GitConnectionTestResult } from '@app/services/models/git-connection-test-result.type';
import { ConfirmDialogComponent } from '@shared/components/dialogs/confirm/confirm-dialog.component';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { SshHostKeyDialogComponent } from '@shared/components/dialogs/ssh-host-key/ssh-host-key-dialog.component';
import { type SshHostKeyDialogData } from '@shared/components/dialogs/ssh-host-key/models/ssh-host-key-dialog-data.type';

@Injectable({ providedIn: 'root' })
export class LibrarySyncDialogsService {
    private readonly _dialog = inject(MatDialog);

    public async confirm(data: ConfirmDialogData): Promise<boolean> {
        const dialogRef = this._dialog.open<ConfirmDialogComponent, ConfirmDialogData, boolean>(
            ConfirmDialogComponent,
            { data, width: '480px', maxWidth: '95vw' }
        );
        return Boolean(await firstValueFrom(dialogRef.afterClosed()));
    }

    public async confirmHostKey(result: GitConnectionTestResult): Promise<boolean> {
        const data: SshHostKeyDialogData = {
            mode: result.status === 'hostKeyMismatch' ? 'mismatch' : 'new',
            host: result.host ?? '',
            port: result.port ?? 22,
            keyType: result.keyType ?? 'unknown',
            fingerprint: result.fingerprint ?? '',
            expectedFingerprint: result.expectedFingerprint,
        };
        const dialogRef = this._dialog.open<SshHostKeyDialogComponent, SshHostKeyDialogData, boolean>(
            SshHostKeyDialogComponent,
            { data, width: '600px', maxWidth: '95vw', maxHeight: '90vh' }
        );
        return Boolean(await firstValueFrom(dialogRef.afterClosed()));
    }
}
