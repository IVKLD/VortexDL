import { StorageType } from '@app/pages/settings-view/models/storage-type.enum';

export type StorageInfo = {
    name: string;
    path: string;
    storageType: StorageType;
};
