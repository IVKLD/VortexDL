export interface SshKeyInfo {
    exists: boolean;
    publicKey: string | null;
    fingerprint: string | null;
}
