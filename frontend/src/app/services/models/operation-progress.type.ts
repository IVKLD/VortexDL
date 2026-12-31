import { OperationKind } from '@app/services/models/operation-kind.enum';
import { OperationStatus } from '@app/services/models/operation-status.enum';

export interface OperationProgress {
    kind: OperationKind;
    id: string;
    label: string;
    phase: string;
    current: number;
    total: number | null;
    status: OperationStatus;
    error: string | null;
}
