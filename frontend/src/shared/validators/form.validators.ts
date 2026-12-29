import { SchemaPath, validate } from '@angular/forms/signals';

export const parseHttpUrl = (value: string): URL | null => {
    try {
        const url = new URL(value.trim());
        if ((url.protocol !== 'http:' && url.protocol !== 'https:') || !url.hostname) {
            return null;
        }
        return url;
    } catch {
        return null;
    }
};

export const isSoundCloudHost = (hostname: string): boolean => {
    const host = hostname.toLowerCase();
    return (
        host === 'soundcloud.com' ||
        host.endsWith('.soundcloud.com') ||
        host === 'soundcloud.cloud' ||
        host.endsWith('.soundcloud.cloud')
    );
};

export const isYouTubeHost = (hostname: string): boolean => {
    const host = hostname.toLowerCase();
    return host === 'youtu.be' || host === 'youtube.com' || host.endsWith('.youtube.com');
};

export const isSoundCloudUrl = (value: string): boolean => {
    const url = parseHttpUrl(value);
    return url !== null && isSoundCloudHost(url.hostname) && url.pathname.length > 1;
};

export const isYouTubeUrl = (value: string): boolean => {
    const url = parseHttpUrl(value);
    return url !== null && isYouTubeHost(url.hostname) && url.pathname.length > 1;
};

export const isSoundCloudOrYouTubeUrl = (value: string): boolean =>
    isSoundCloudUrl(value) || isYouTubeUrl(value);

const validateUrlFormat = (
    path: SchemaPath<string>,
    predicate: (value: string) => boolean,
    kind: string,
    message: string,
) => {
    validate(path, ctx => {
        const value = ctx.value().trim();
        if (!value) return null;
        return predicate(value) ? null : { kind, message };
    });
};

export const soundCloudUrl = (path: SchemaPath<string>) => {
    validateUrlFormat(path, isSoundCloudUrl, 'soundcloudUrl', 'Invalid SoundCloud URL');
};

export const youTubeUrl = (path: SchemaPath<string>) => {
    validateUrlFormat(path, isYouTubeUrl, 'youtubeUrl', 'Invalid YouTube URL');
};

export const downloadUrl = (path: SchemaPath<string>) => {
    validateUrlFormat(path, isSoundCloudOrYouTubeUrl, 'downloadUrl', 'Invalid SoundCloud or YouTube URL');
};
