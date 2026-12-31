import { InjectionToken } from '@angular/core';
import { StorageHistoryService } from '@shared/services/storage-history.service';

export const createStorageHistoryToken = (
    name: string,
    key: string,
    maxItems?: number
): InjectionToken<StorageHistoryService> => new InjectionToken<StorageHistoryService>(name, {
    providedIn: 'root',
    factory: () => new StorageHistoryService(key, maxItems),
});
