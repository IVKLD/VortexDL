import { OperationProgress } from '@app/services/models/operation-progress.type';

export function operationsEqual(a: OperationProgress | undefined, b: OperationProgress): boolean {
    return !!a && a.kind === b.kind && a.id === b.id && a.label === b.label && a.phase === b.phase
        && a.current === b.current && a.total === b.total && a.status === b.status && a.error === b.error;
}
