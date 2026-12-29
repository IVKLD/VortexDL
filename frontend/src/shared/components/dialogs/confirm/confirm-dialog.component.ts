import { Component, inject } from '@angular/core';
import { MatButton } from '@angular/material/button';
import {
    MAT_DIALOG_DATA,
    MatDialogActions,
    MatDialogClose,
    MatDialogContent,
    MatDialogTitle,
} from '@angular/material/dialog';
import { MatIcon } from '@angular/material/icon';

export interface ConfirmDialogData {
    title: string;
    message: string;
    confirmLabel: string;
    icon?: string;
    danger?: boolean;
}

@Component({
    selector: 'app-confirm-dialog',
    imports: [MatButton, MatDialogActions, MatDialogClose, MatDialogContent, MatDialogTitle, MatIcon],
    templateUrl: './confirm-dialog.component.html',
    styleUrl: './confirm-dialog.component.scss',
})
export class ConfirmDialogComponent {
    protected readonly data = inject<ConfirmDialogData>(MAT_DIALOG_DATA);
}
