import { OperationKind } from '@shared/models/operation-kind.enum';
import { OperationStatus } from '@shared/models/operation-status.enum';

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
