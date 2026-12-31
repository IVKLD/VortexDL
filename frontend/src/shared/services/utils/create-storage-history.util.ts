import { StorageHistoryHelper } from '@shared/services/models/storage-history-helper.type';

export const createStorageHistory = (key: string, maxItems = 10): StorageHistoryHelper => ({
    load(): string[] {
        try {
            const stored = localStorage.getItem(key);
            if (!stored) return [];

            const parsed: unknown = JSON.parse(stored);
            if (!Array.isArray(parsed)) return [];

            return parsed.filter((item): item is string => typeof item === 'string').slice(0, maxItems);
        } catch {
            return [];
        }
    },
    add(current: string[], item: string): string[] {
        const trimmed = item.trim();
        if (!trimmed) return current;

        const filtered = current.filter(i => i.toLowerCase() !== trimmed.toLowerCase());
        const updated = [trimmed, ...filtered].slice(0, maxItems);

        try {
            localStorage.setItem(key, JSON.stringify(updated));
        } catch {
            // Ignore localStorage error
        }

        return updated;
    },
    remove(current: string[], item: string): string[] {
        const updated = current.filter(i => i !== item);

        try {
            localStorage.setItem(key, JSON.stringify(updated));
        } catch {
            // Ignore localStorage error
        }

        return updated;
    },
    clear(): string[] {
        try {
            localStorage.removeItem(key);
        } catch {
            // Ignore localStorage error
        }

        return [];
    },
});
