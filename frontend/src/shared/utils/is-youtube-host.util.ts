export const isYouTubeHost = (hostname: string): boolean => {
    const host = hostname.toLowerCase();
    return host === 'youtu.be' || host === 'youtube.com' || host.endsWith('.youtube.com');
};
