export interface StorageHistoryHelper {
    load(): string[];
    add(current: string[], item: string): string[];
    remove(current: string[], item: string): string[];
    clear(): string[];
}
