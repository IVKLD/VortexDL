import { Component, inject, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatButton, MatIconButton } from '@angular/material/button';
import { MatButtonToggle, MatButtonToggleGroup } from '@angular/material/button-toggle';
import { MatInput } from '@angular/material/input';
import { MatError, MatFormField, MatHint, MatLabel, MatSuffix } from '@angular/material/form-field';
import { MatTooltip } from '@angular/material/tooltip';
import { MatProgressBar } from '@angular/material/progress-bar';
import { FieldTree, FormField } from '@angular/forms/signals';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { PasswordToggleDirective } from '@shared/directives/password-toggle.directive';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SyncProviderType } from '@app/pages/settings-view/models/sync-provider-type.enum';
import { SyncState } from './sync.state';

@Component({
    selector: 'app-sync-section',
    imports: [
        MatIcon,
        MatInput,
        MatFormField,
        MatHint,
        MatLabel,
        MatSuffix,
        MatError,
        FormField,
        MatTooltip,
        MatButton,
        MatIconButton,
        MatButtonToggleGroup,
        MatButtonToggle,
        MatProgressBar,
        PasswordToggleDirective,
    ],
    providers: [SyncState],
    templateUrl: './sync-section.component.html',
    styleUrl: './sync-section.component.scss',
})
export class SyncSectionComponent {
    private readonly tracking = inject(DownloadTrackingService);
    protected readonly syncState = inject(SyncState);

    public readonly form = input.required<FieldTree<SettingsFormModel['webdav']>>();
    public readonly SyncProviderType = SyncProviderType;

    protected activeBackupOp() {
        const exp = this.tracking.getOperation('backup-export');
        if (exp && !exp.done) return exp;
        const imp = this.tracking.getOperation('backup-import');
        if (imp && !imp.done) return imp;
        return exp ?? imp;
    }
}

