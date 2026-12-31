import { Component, input, output } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatTooltip } from '@angular/material/tooltip';
import { OperationKind } from '@app/services/models/operation-kind.enum';
import { OperationProgress } from '@app/services/models/operation-progress.type';
import { OperationStatus } from '@app/services/models/operation-status.enum';
import { OperationProgressComponent } from '@shared/components/operation-progress/operation-progress.component';
import { OPERATION_ICONS } from '@shared/components/active-operations/constants/operation-icons.constant';

@Component({
    selector: 'app-active-operations',
    templateUrl: './active-operations.html',
    styleUrl: './active-operations.scss',
    imports: [MatIcon, MatIconButton, MatTooltip, OperationProgressComponent],
})
export class ActiveOperationsComponent {
    public readonly items = input.required<OperationProgress[]>();
    protected readonly OperationStatus = OperationStatus;
    public readonly dismiss = output<string>();

    protected iconFor(op: OperationProgress): string {
        if (op.status === OperationStatus.Failed) return 'error';
        if (op.status === OperationStatus.Done) return 'check_circle';
        return OPERATION_ICONS[op.kind];
    }

    protected isSyncOperation(op: OperationProgress): boolean {
        return op.kind === OperationKind.AdbLibrarySync || op.kind === OperationKind.GitLibrarySync;
    }
}
