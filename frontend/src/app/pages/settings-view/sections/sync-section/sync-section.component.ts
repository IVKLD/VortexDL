import { Component, inject, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatButton } from '@angular/material/button';
import { MatButtonToggle, MatButtonToggleGroup } from '@angular/material/button-toggle';
import { MatInput } from '@angular/material/input';
import { MatError, MatFormField, MatHint, MatLabel } from '@angular/material/form-field';
import { MatTooltip } from '@angular/material/tooltip';
import { FieldTree, FormField } from '@angular/forms/signals';
import { DownloadTrackingService } from '@app/services/downloads/download-tracking.service';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { PasswordFieldComponent } from '@shared/components/password-field/password-field.component';
import { OperationProgressComponent } from '@shared/components/operation-progress/operation-progress.component';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SyncProviderType } from '@app/pages/settings-view/models/sync-provider-type.enum';
import { SyncState } from './sync.state';
import { OperationId } from '@shared/models/operation-id.enum';
import { OperationStatus } from '@shared/models/operation-status.enum';

@Component({
    selector: 'app-sync-section',
    imports: [
        MatIcon,
        MatInput,
        MatFormField,
        MatHint,
        MatLabel,
        MatError,
        FormField,
        MatTooltip,
        MatButton,
        MatButtonToggleGroup,
        MatButtonToggle,
        FieldErrorDirective,
        PasswordFieldComponent,
        OperationProgressComponent,
    ],
    providers: [SyncState],
    templateUrl: './sync-section.component.html',
    styleUrl: './sync-section.component.scss',
})
export class SyncSectionComponent {
    private readonly tracking = inject(DownloadTrackingService);
    protected readonly syncState = inject(SyncState);

    public readonly form = input.required<FieldTree<SettingsFormModel['webdav']>>();
    protected readonly OperationStatus = OperationStatus;
    public readonly SyncProviderType = SyncProviderType;

    protected activeBackupOp() {
        return this.tracking.getActiveOperation([OperationId.BackupExport, OperationId.BackupImport]);
    }
}

