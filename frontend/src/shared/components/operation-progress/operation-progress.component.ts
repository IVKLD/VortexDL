import { booleanAttribute, Component, computed, input } from '@angular/core';
import { MatProgressBar } from '@angular/material/progress-bar';
import { OperationProgress } from '@app/services/models/operation-progress.type';
import { OperationStatus } from '@app/services/models/operation-status.enum';
import { operationPercent } from '@app/services/utils/operation-percent.util';
import { OperationProgressBar } from '@shared/components/operation-progress/models/operation-progress-bar.type';

@Component({
    selector: 'app-operation-progress',
    imports: [MatProgressBar],
    templateUrl: './operation-progress.component.html',
    styleUrl: './operation-progress.component.scss',
})
export class OperationProgressComponent {
    public readonly operation = input.required<OperationProgress>();
    public readonly showCount = input(false, { transform: booleanAttribute });

    protected readonly progressBar = computed<OperationProgressBar | null>(() => {
        const op = this.operation();
        if (op.total !== null && op.total > 0) return { mode: 'determinate', value: operationPercent(op) };
        if (op.status === OperationStatus.Failed) return null;
        if (op.status === OperationStatus.Done) return { mode: 'determinate', value: 100 };
        return { mode: 'indeterminate', value: 0 };
    });
}
