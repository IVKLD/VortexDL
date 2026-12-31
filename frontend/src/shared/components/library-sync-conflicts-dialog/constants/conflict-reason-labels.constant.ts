import { ConflictReason } from '@app/services/models/conflict-reason.enum';

export const CONFLICT_REASON_LABELS: Record<ConflictReason, string> = {
    [ConflictReason.BothModified]: 'Both modified',
    [ConflictReason.BothAdded]: 'Both added',
    [ConflictReason.DeleteVsModify]: 'Deleted locally, modified remotely',
    [ConflictReason.ModifyVsDelete]: 'Modified locally, deleted remotely',
};
