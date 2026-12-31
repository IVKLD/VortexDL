import { Injectable } from '@angular/core';
import { AbstractControl, FormGroupDirective, NgForm } from '@angular/forms';
import { Field } from '@angular/forms/signals';
import { ErrorStateMatcher } from '@angular/material/core';

/**
 * Shows invalid state immediately for any invalid field instead of waiting for blur.
 * Required fields are marked in schemas, so empty/invalid values are highlighted right away.
 */
@Injectable()
export class ImmediateErrorStateMatcher extends ErrorStateMatcher {
    override isErrorState(
        control: AbstractControl | null,
        _form: FormGroupDirective | NgForm | null
    ): boolean {
        return !!(control && control.invalid);
    }

    override isSignalErrorState(field: Field<unknown> | null): boolean {
        return !!field && field().invalid();
    }
}
