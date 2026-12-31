import { GitConnectionTestStatus } from '@app/services/models/git-connection-test-status.enum';

export interface GitConnectionTestResult {
    status: GitConnectionTestStatus;
    message: string;
    host?: string;
    port?: number;
    keyType?: string;
    fingerprint?: string;
    expectedFingerprint?: string;
}
