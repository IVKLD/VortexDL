import { Component, input, output } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatProgressBar } from '@angular/material/progress-bar';
import { OperationProgress } from '@app/services/models/operation-progress.type';
import { operationPercent } from '@app/services/utils/operation-percent.util';

@Component({
    selector: 'app-active-operations',
    templateUrl: './active-operations.html',
    styleUrl: './active-operations.scss',
    imports: [MatIcon, MatIconButton, MatProgressBar],
})
export class ActiveOperationsComponent {
    public readonly items = input.required<OperationProgress[]>();
    protected readonly operationPercent = operationPercent;
    public readonly dismiss = output<string>();

    protected iconFor(op: OperationProgress): string {
        if (op.error) return 'error';
        if (op.done) return 'check_circle';
        if (op.id.startsWith('adb-pull:')) return 'download';
        if (op.id.startsWith('adb-sync:')) return 'sync';
        if (op.id === 'backup-export') return 'cloud_upload';
        if (op.id === 'backup-import') return 'cloud_download';
        if (op.id === 'library-reindex') return 'library_music';
        return 'sync';
    }

}
