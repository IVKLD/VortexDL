import { OperationKind } from '@app/services/models/operation-kind.enum';

export const OPERATION_ICONS: Record<OperationKind, string> = {
    [OperationKind.AdbPull]: 'download',
    [OperationKind.AdbLibrarySync]: 'sync',
    [OperationKind.GitLibrarySync]: 'sync',
    [OperationKind.BackupExport]: 'cloud_upload',
    [OperationKind.BackupImport]: 'cloud_download',
    [OperationKind.LibraryReindex]: 'library_music',
    [OperationKind.SendToPlayer]: 'sync',
};
