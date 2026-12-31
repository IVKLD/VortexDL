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
