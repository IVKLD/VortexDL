import { computed, Directive, input } from '@angular/core';
import { type SignalFieldErrors } from '@shared/models/signal-field-errors.type';

@Directive({
    selector: 'mat-error[appFieldError]',
    host: {
        '[textContent]': 'message()',
    },
})
export class FieldErrorDirective {
    public readonly appFieldError = input.required<SignalFieldErrors>();

    protected readonly message = computed(() => {
        const field = this.appFieldError();
        if (!field.invalid()) return '';
        return field.errors()[0]?.message || 'Invalid value';
    });
}
