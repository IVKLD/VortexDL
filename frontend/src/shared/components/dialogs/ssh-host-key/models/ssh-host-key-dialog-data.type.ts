export interface SshHostKeyDialogData {
    mode: 'new' | 'mismatch';
    host: string;
    port: number;
    keyType: string;
    fingerprint: string;
    expectedFingerprint?: string;
}
