import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom } from 'rxjs';
import { ConfirmDialogComponent } from '@shared/components/dialogs/confirm/confirm-dialog.component';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { DialogResult } from '@shared/models/dialog-result.enum';

@Injectable({ providedIn: 'root' })
export class ConfirmDialogService {
    private readonly _dialog = inject(MatDialog);

    public async open(data: ConfirmDialogData, width = '480px'): Promise<boolean> {
        const dialogRef = this._dialog.open<ConfirmDialogComponent, ConfirmDialogData, DialogResult>(
            ConfirmDialogComponent,
            { data, width, maxWidth: '95vw' },
        );

        return (await firstValueFrom(dialogRef.afterClosed())) === DialogResult.Confirmed;
    }
}
