import { ConflictDto } from '@app/services/models/conflict-dto.type';
import { SyncOutcomeStatus } from '@app/services/models/sync-outcome-status.enum';

export interface SyncOutcomeDto {
    status: SyncOutcomeStatus;
    pulled: number;
    deletedLocal: number;
    pushed: number;
    deletedRemote: number;
    conflicts: ConflictDto[];
    message: string;
}
