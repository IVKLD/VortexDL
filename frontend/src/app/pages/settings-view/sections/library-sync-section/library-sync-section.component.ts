import { Component, inject, input } from '@angular/core';
import { FieldTree, FormField } from '@angular/forms/signals';
import { MatButton } from '@angular/material/button';
import { MatDivider } from '@angular/material/divider';
import { MatError, MatFormField, MatHint, MatLabel } from '@angular/material/form-field';
import { MatIcon } from '@angular/material/icon';
import { MatInput } from '@angular/material/input';
import { MatOption, MatSelect } from '@angular/material/select';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { PasswordFieldComponent } from '@shared/components/password-field/password-field.component';
import { SettingsSwitchCardComponent } from '../../components/settings-switch-card/settings-switch-card.component';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { LibrarySyncState } from './library-sync.state';
import { LibrarySyncStatusComponent } from './components/library-sync-status/library-sync-status.component';
import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';
import { GitConnectionTestStatus } from '@app/services/models/git-connection-test-status.enum';

@Component({
    selector: 'app-library-sync-section',
    imports: [
        FormField,
        LibrarySyncStatusComponent,
        MatButton,
        MatDivider,
        MatError,
        MatFormField,
        MatHint,
        MatIcon,
        MatInput,
        MatLabel,
        MatOption,
        MatSelect,
        FieldErrorDirective,
        PasswordFieldComponent,
        SettingsSwitchCardComponent,
    ],
    providers: [LibrarySyncState],
    templateUrl: './library-sync-section.component.html',
    styleUrl: './library-sync-section.component.scss',
})
export class LibrarySyncSectionComponent {
    protected readonly state = inject(LibrarySyncState);

    public readonly form = input.required<FieldTree<SettingsFormModel['librarySync']>>();
    protected readonly SshAuthMode = SshAuthMode;
    protected readonly GitConnectionTestStatus = GitConnectionTestStatus;
}
