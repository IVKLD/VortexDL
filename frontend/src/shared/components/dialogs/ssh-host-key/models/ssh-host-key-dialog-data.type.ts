import { SshHostKeyDialogMode } from '@shared/components/dialogs/ssh-host-key/models/ssh-host-key-dialog-mode.enum';

export interface SshHostKeyDialogData {
    mode: SshHostKeyDialogMode;
    host: string;
    port: number;
    keyType: string;
    fingerprint: string;
    expectedFingerprint?: string;
}
