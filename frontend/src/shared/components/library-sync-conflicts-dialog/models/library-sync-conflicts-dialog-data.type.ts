import { ConflictDto } from '@app/services/models/conflict-dto.type';

export interface LibrarySyncConflictsDialogData {
    conflicts: ConflictDto[];
    peerName: string;
    localDeviceName?: string;
}
