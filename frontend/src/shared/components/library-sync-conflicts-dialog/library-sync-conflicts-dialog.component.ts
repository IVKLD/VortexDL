import { Component, inject, signal } from '@angular/core';
import { MatButton } from '@angular/material/button';
import { MatButtonToggle, MatButtonToggleChange, MatButtonToggleGroup } from '@angular/material/button-toggle';
import {
    MAT_DIALOG_DATA,
    MatDialogActions,
    MatDialogContent,
    MatDialogRef,
    MatDialogTitle,
} from '@angular/material/dialog';
import { MatIcon } from '@angular/material/icon';
import { ConflictReason } from '@app/services/models/conflict-reason.enum';
import { Resolution } from '@app/services/models/resolution.enum';
import { LibrarySyncConflictsDialogData } from '@shared/components/library-sync-conflicts-dialog/models/library-sync-conflicts-dialog-data.type';
import { ConflictSideComponent } from '@shared/components/library-sync-conflicts-dialog/components/conflict-side/conflict-side.component';
import { CONFLICT_REASON_LABELS } from '@shared/components/library-sync-conflicts-dialog/constants/conflict-reason-labels.constant';

@Component({
    selector: 'app-library-sync-conflicts-dialog',
    imports: [
        MatButton,
        MatButtonToggle,
        MatButtonToggleGroup,
        MatDialogActions,
        MatDialogContent,
        MatDialogTitle,
        MatIcon,
        ConflictSideComponent,
    ],
    templateUrl: './library-sync-conflicts-dialog.component.html',
    styleUrl: './library-sync-conflicts-dialog.component.scss',
})
export class LibrarySyncConflictsDialogComponent {
    private readonly _dialogRef = inject<
        MatDialogRef<LibrarySyncConflictsDialogComponent, Record<string, Resolution> | undefined>
    >(MatDialogRef);

    protected readonly data = inject<LibrarySyncConflictsDialogData>(MAT_DIALOG_DATA);
    protected readonly Resolution = Resolution;

    protected readonly resolutions = signal<Record<string, Resolution>>(
        Object.fromEntries(this.data.conflicts.map((conflict) => [conflict.key, Resolution.Skip]))
    );

    protected resolutionFor(key: string): Resolution {
        return this.resolutions()[key] ?? Resolution.Skip;
    }

    protected setResolution(key: string, event: MatButtonToggleChange) {
        const value: unknown = event.value;

        if (value === Resolution.Local || value === Resolution.Remote || value === Resolution.Skip) {
            this.resolutions.update((current) => ({ ...current, [key]: value }));
        }
    }

    protected reasonLabel(reason: ConflictReason): string {
        return CONFLICT_REASON_LABELS[reason];
    }

    protected missingLabel(reason: ConflictReason): string {
        return reason === ConflictReason.DeleteVsModify || reason === ConflictReason.ModifyVsDelete
            ? 'Deleted'
            : 'Missing';
    }

    protected cancel() {
        this._dialogRef.close(undefined);
    }

    protected confirm() {
        this._dialogRef.close(this.resolutions());
    }
}
