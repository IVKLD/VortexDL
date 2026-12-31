export const isSoundCloudHost = (hostname: string): boolean => {
    const host = hostname.toLowerCase();
    return (
        host === 'soundcloud.com' ||
        host.endsWith('.soundcloud.com') ||
        host === 'soundcloud.cloud' ||
        host.endsWith('.soundcloud.cloud')
    );
};
