export interface TrustHostRequest {
    host: string;
    port: number;
    fingerprint: string;
    replace: boolean;
}
