import { booleanAttribute, Component, computed, input } from '@angular/core';
import { MatProgressBar } from '@angular/material/progress-bar';
import { OperationProgress } from '@shared/models/operation-progress.type';
import { OperationStatus } from '@shared/models/operation-status.enum';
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

        if (op.total !== null && op.total > 0) {
            const value = Math.min(100, Math.round((op.current / op.total) * 100));
            return { mode: 'determinate', value };
        }

        if (op.status === OperationStatus.Failed) return null;
        if (op.status === OperationStatus.Done) return { mode: 'determinate', value: 100 };
        return { mode: 'indeterminate', value: 0 };
    });
}
