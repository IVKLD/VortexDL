import { Component, inject, input } from '@angular/core';
import { FieldTree, FormField } from '@angular/forms/signals';
import { MatButton } from '@angular/material/button';
import { MatDivider } from '@angular/material/divider';
import { MatError, MatFormField, MatHint, MatLabel } from '@angular/material/form-field';
import { MatIcon } from '@angular/material/icon';
import { MatInput } from '@angular/material/input';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { SettingsSwitchCardComponent } from '../../components/settings-switch-card/settings-switch-card.component';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { GitConnectionTestStatus } from '@app/services/library-sync/models/git-connection-test-status.enum';
import { LibrarySyncState } from './library-sync.state';
import { LibrarySyncKeyState } from './library-sync-key.state';
import { LibrarySyncConnectionFieldsComponent } from './components/library-sync-connection-fields/library-sync-connection-fields.component';
import { LibrarySyncStatusComponent } from './components/library-sync-status/library-sync-status.component';

@Component({
    selector: 'app-library-sync-section',
    imports: [
        FormField,
        LibrarySyncConnectionFieldsComponent,
        LibrarySyncStatusComponent,
        MatButton,
        MatDivider,
        MatError,
        MatFormField,
        MatHint,
        MatIcon,
        MatInput,
        MatLabel,
        FieldErrorDirective,
        SettingsSwitchCardComponent,
    ],
    providers: [LibrarySyncState, LibrarySyncKeyState],
    templateUrl: './library-sync-section.component.html',
    styleUrl: './library-sync-section.component.scss',
})
export class LibrarySyncSectionComponent {
    protected readonly state = inject(LibrarySyncState);

    public readonly form = input.required<FieldTree<SettingsFormModel['librarySync']>>();
    protected readonly GitConnectionTestStatus = GitConnectionTestStatus;
}
