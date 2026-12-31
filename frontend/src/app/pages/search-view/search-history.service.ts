import { Injectable } from '@angular/core';
import { BaseStorageHistoryService } from '@shared/services/base-storage-history.service';

@Injectable({ providedIn: 'root' })
export class SearchHistoryService extends BaseStorageHistoryService {
    constructor() {
        super('search_history', 10);
    }
}
