export interface GitStatusDto {
    enabled: boolean;
    remoteUrl: string;
    branch: string;
    repoInitialized: boolean;
    lfsAvailable: boolean;
}
