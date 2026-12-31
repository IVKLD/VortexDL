import { createStorageHistoryToken } from '@shared/services/utils/create-storage-history-token.util';

export const SEARCH_HISTORY = createStorageHistoryToken('SEARCH_HISTORY', 'search_history', 10);
