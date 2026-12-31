export type LibrarySyncSettings = {
    enabled: boolean;
    autoSync: boolean;
    remoteUrl: string;
    branch: string;
    deviceName: string;
    sshAuthMode: 'system' | 'app';
    username: string;
    password: string;
};
