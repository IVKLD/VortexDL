import { Component, inject, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatButton } from '@angular/material/button';
import { MatInput } from '@angular/material/input';
import { MatError, MatFormField, MatHint, MatLabel } from '@angular/material/form-field';
import { FieldTree, FormField } from '@angular/forms/signals';
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { MatTooltip } from '@angular/material/tooltip';
import { SoundcloudState } from './soundcloud.state';

@Component({
    selector: 'app-soundcloud-section',
    imports: [
        MatIcon,
        MatInput,
        MatFormField,
        MatHint,
        MatLabel,
        MatError,
        FormField,
        FieldErrorDirective,
        MatTooltip,
        MatButton,
    ],
    providers: [SoundcloudState],
    templateUrl: './soundcloud-section.component.html',
    styleUrl: './soundcloud-section.component.scss',
})
export class SoundcloudSectionComponent {
    protected readonly state = inject(SoundcloudState);

    public readonly form = input.required<FieldTree<SettingsFormModel['soundcloud']>>();
}
