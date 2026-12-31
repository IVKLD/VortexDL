import { Component, input } from '@angular/core';
import { FieldTree, FormField } from '@angular/forms/signals';
import { MatError, MatFormField, MatHint, MatLabel } from '@angular/material/form-field';
import { MatIcon } from '@angular/material/icon';
import { MatInput } from '@angular/material/input';
import { MatOption, MatSelect } from '@angular/material/select';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { PasswordFieldComponent } from '@shared/components/password-field/password-field.component';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';
import { LibrarySyncKeyComponent } from '../library-sync-key/library-sync-key.component';

@Component({
    selector: 'app-library-sync-connection-fields',
    imports: [
        FormField,
        LibrarySyncKeyComponent,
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
    ],
    templateUrl: './library-sync-connection-fields.component.html',
    styleUrl: './library-sync-connection-fields.component.scss',
})
export class LibrarySyncConnectionFieldsComponent {
    public readonly form = input.required<FieldTree<SettingsFormModel['librarySync']>>();
    protected readonly SshAuthMode = SshAuthMode;
}
