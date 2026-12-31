import { Component, input } from '@angular/core';
import { FieldTree, FormField } from '@angular/forms/signals';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatFormField, MatHint, MatLabel, MatSuffix } from '@angular/material/form-field';
import { MatInput } from '@angular/material/input';
import { MatTooltip } from '@angular/material/tooltip';
import { PasswordToggleDirective } from '@shared/directives/password-toggle.directive';

@Component({
    selector: 'app-password-field',
    imports: [
        FormField,
        MatFormField,
        MatHint,
        MatLabel,
        MatSuffix,
        MatInput,
        MatIcon,
        MatIconButton,
        MatTooltip,
        PasswordToggleDirective,
    ],
    templateUrl: './password-field.component.html',
    styleUrl: './password-field.component.scss',
})
export class PasswordFieldComponent {
    public readonly field = input.required<FieldTree<string>>();
    public readonly label = input.required<string>();
    public readonly hint = input.required<string>();
    public readonly icon = input('key');
    public readonly subject = input('password');
    public readonly autocomplete = input<string | null>(null);
}
