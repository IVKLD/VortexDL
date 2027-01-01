import { signal } from '@angular/core';
import { FieldTree } from '@angular/forms/signals';
import { Observable, finalize } from 'rxjs';
import { logError } from '@shared/utils/log-error.util';

export abstract class FieldTesterState {
    public readonly isTesting = signal(false);

    protected runTest(field: FieldTree<string>, testFn: (value: string) => Observable<unknown>) {
        if (!this.canTest(field)) return;

        this.isTesting.set(true);
        testFn(field().value().trim())
            .pipe(finalize(() => this.isTesting.set(false)))
            .subscribe({
                error: logError('Failed to test setting'),
            });
    }

    public canTest(field: FieldTree<string>): boolean {
        const value = field().value();
        return !this.isTesting() && value.trim().length > 0 && field().valid();
    }
}
