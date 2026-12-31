import { createStorageHistoryToken } from '@shared/services/utils/create-storage-history-token.util';

export const DOWNLOAD_HISTORY = createStorageHistoryToken(
    'DOWNLOAD_HISTORY',
    'vortexdl_download_history',
    5
);
