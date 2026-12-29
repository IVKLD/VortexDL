export type SoundcloudSettings = {
    profileUrl: string;
    syncInterval: number;
    autoSync: boolean;
    cachedClientId?: string | null;
}

export type DownloadSettings = {
    outputPath: string;
    maxConcurrent: number;
    namingTemplate: string;
}

export type SystemSettings = {
    limitPerPage: number;
    maxRetries: number;
}

export type NetworkSettings = {
    useProxy: boolean;
    proxyUrl: string;
    fallbackProxies: string[];
    maxConcurrentProxies?: number;
}

export type AdbDeviceSettings = {
    deviceId: string;
    remoteMusicDir: string;
    enabled: boolean;
}

export type AdbSettings = {
    autoSync: boolean;
    devices: AdbDeviceSettings[];
}

export type WebDavSettings = {
    baseUrl: string;
    remoteDir: string;
    username: string;
    password: string;
}

export type LibrarySyncSettings = {
    enabled: boolean;
    autoSync: boolean;
    remoteUrl: string;
    branch: string;
    deviceName: string;
    sshAuthMode: 'system' | 'app';
    username: string;
    password: string;
}

export type SettingsFormModel = {
    soundcloud: SoundcloudSettings;
    downloads: DownloadSettings;
    system: SystemSettings;
    network: NetworkSettings;
    adb: AdbSettings;
    webdav: WebDavSettings;
    librarySync: LibrarySyncSettings;
}
