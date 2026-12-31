import { signal, WritableSignal } from '@angular/core';
import { StorageHistoryHelper } from '@shared/services/models/storage-history-helper.type';
import { createStorageHistory } from '@shared/services/utils/create-storage-history.util';

export abstract class BaseStorageHistoryService {
    private readonly _storage: StorageHistoryHelper;
    public readonly history: WritableSignal<string[]>;

    protected constructor(key: string, maxItems = 10) {
        this._storage = createStorageHistory(key, maxItems);
        this.history = signal<string[]>(this._storage.load());
    }

    public add(item: string): void {
        this.history.update(current => this._storage.add(current, item));
    }

    public remove(item: string): void {
        this.history.update(current => this._storage.remove(current, item));
    }

    public clear(): void {
        this.history.set(this._storage.clear());
    }
}
