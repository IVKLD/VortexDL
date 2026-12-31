import { Injectable } from '@angular/core';
import { BaseStorageHistoryService } from '@shared/services/base-storage-history.service';

@Injectable({ providedIn: 'root' })
export class DownloadHistoryService extends BaseStorageHistoryService {
    constructor() {
        super('vortexdl_download_history', 5);
    }
}
