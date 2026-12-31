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
import { FileSizePipe } from '@shared/pipes/file-size.pipe';
import { type ConflictReason } from '@app/services/models/conflict-reason.type';
import { type Resolution } from '@app/services/models/resolution.type';
import { LibrarySyncConflictsDialogData } from '@shared/components/library-sync-conflicts-dialog/models/library-sync-conflicts-dialog-data.type';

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
        FileSizePipe,
    ],
    templateUrl: './library-sync-conflicts-dialog.component.html',
    styleUrl: './library-sync-conflicts-dialog.component.scss',
})
export class LibrarySyncConflictsDialogComponent {
    private readonly _dialogRef = inject<
        MatDialogRef<LibrarySyncConflictsDialogComponent, Record<string, Resolution> | undefined>
    >(MatDialogRef);

    protected readonly data = inject<LibrarySyncConflictsDialogData>(MAT_DIALOG_DATA);

    protected readonly resolutions = signal<Record<string, Resolution>>(
        Object.fromEntries(this.data.conflicts.map((conflict) => [conflict.key, 'skip' as Resolution]))
    );

    protected resolutionFor(key: string): Resolution {
        return this.resolutions()[key] ?? 'skip';
    }

    protected setResolution(key: string, event: MatButtonToggleChange): void {
        const value: unknown = event.value;

        if (value === 'local' || value === 'remote' || value === 'skip') {
            this.resolutions.update((current) => ({ ...current, [key]: value }));
        }
    }

    protected reasonLabel(reason: ConflictReason): string {
        switch (reason) {
            case 'bothModified':
                return 'Both modified';
            case 'bothAdded':
                return 'Both added';
            case 'deleteVsModify':
                return 'Deleted locally, modified remotely';
            case 'modifyVsDelete':
                return 'Modified locally, deleted remotely';
            default:
                return reason;
        }
    }

    protected missingLabel(reason: ConflictReason): string {
        return reason === 'deleteVsModify' || reason === 'modifyVsDelete' ? 'Deleted' : 'Missing';
    }

    protected cancel(): void {
        this._dialogRef.close(undefined);
    }

    protected confirm(): void {
        this._dialogRef.close(this.resolutions());
    }
}
