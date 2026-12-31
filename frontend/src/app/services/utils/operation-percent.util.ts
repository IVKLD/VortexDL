import { OperationProgress } from '@app/services/models/operation-progress.type';

export const operationPercent = (op: OperationProgress): number => {
    if (!op.total || op.total <= 0) return 0;
    return Math.min(100, Math.round((op.current / op.total) * 100));
};
