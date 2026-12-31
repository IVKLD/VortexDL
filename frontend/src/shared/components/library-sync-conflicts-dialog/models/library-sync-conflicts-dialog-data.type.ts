import { ConflictDto } from '@app/services/library-sync/models/conflict-dto.type';

export interface LibrarySyncConflictsDialogData {
    conflicts: ConflictDto[];
    peerName: string;
    localDeviceName?: string;
}
