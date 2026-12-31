import { Component, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatInput } from '@angular/material/input';
import { MatFormField, MatHint, MatLabel, MatError } from '@angular/material/form-field';
import { FieldTree, FormField } from '@angular/forms/signals';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';

@Component({
    selector: 'app-downloads-section',
    imports: [
        MatIcon,
        MatInput,
        MatFormField,
        MatHint,
        MatLabel,
        MatError,
        FormField,
        FieldErrorDirective,
    ],
    templateUrl: './downloads-section.component.html',
    styleUrl: './downloads-section.component.scss'
})
export class DownloadsSectionComponent {
    public readonly downloadsForm = input.required<FieldTree<SettingsFormModel['downloads']>>();
    public readonly systemForm = input.required<FieldTree<SettingsFormModel['system']>>();
}
