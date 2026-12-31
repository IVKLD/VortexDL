import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';

export type LibrarySyncSettings = {
    enabled: boolean;
    autoSync: boolean;
    remoteUrl: string;
    branch: string;
    deviceName: string;
    sshAuthMode: SshAuthMode;
    username: string;
    password: string;
};
