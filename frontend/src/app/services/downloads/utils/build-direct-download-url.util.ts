export const buildDirectDownloadUrl = (url: string): string =>
    `/api/download/direct?url=${encodeURIComponent(url)}`;
