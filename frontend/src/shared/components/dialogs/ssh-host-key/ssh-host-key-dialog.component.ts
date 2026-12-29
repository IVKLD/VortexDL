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

export interface SshHostKeyDialogData {
    mode: 'new' | 'mismatch';
    host: string;
    port: number;
    keyType: string;
    fingerprint: string;
    expectedFingerprint?: string;
}

@Component({
    selector: 'app-ssh-host-key-dialog',
    imports: [MatButton, MatDialogActions, MatDialogClose, MatDialogContent, MatDialogTitle, MatIcon],
    templateUrl: './ssh-host-key-dialog.component.html',
    styleUrl: './ssh-host-key-dialog.component.scss',
})
export class SshHostKeyDialogComponent {
    protected readonly data = inject<SshHostKeyDialogData>(MAT_DIALOG_DATA);

    protected get hostLabel(): string {
        return this.data.port === 22 ? this.data.host : `${this.data.host}:${this.data.port}`;
    }
}
