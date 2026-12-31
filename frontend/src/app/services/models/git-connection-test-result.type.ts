export interface GitConnectionTestResult {
    status: 'ok' | 'hostKeyRequired' | 'hostKeyMismatch' | 'error';
    message: string;
    host?: string;
    port?: number;
    keyType?: string;
    fingerprint?: string;
    expectedFingerprint?: string;
}
