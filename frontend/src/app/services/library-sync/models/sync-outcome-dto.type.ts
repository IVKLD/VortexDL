import { ConflictDto } from './conflict-dto.type';
import { SyncOutcomeStatus } from './sync-outcome-status.enum';

export interface SyncOutcomeDto {
    status: SyncOutcomeStatus;
    pulled: number;
    deletedLocal: number;
    pushed: number;
    deletedRemote: number;
    conflicts: ConflictDto[];
    message: string;
}
