import { Component, input, output } from '@angular/core';
import { takeUntilDestroyed, toObservable } from '@angular/core/rxjs-interop';
import { MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { MatTooltip } from '@angular/material/tooltip';
import { EMPTY, switchMap, tap, timer } from 'rxjs';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-active-download-errors',
    imports: [MatIcon, MatIconButton, MatTooltip],
    templateUrl: './active-download-errors.component.html',
    styleUrl: './active-download-errors.component.scss',
    host: { class: 'slide-in' },
})
export class ActiveDownloadErrorsComponent {
    public readonly errors = input.required<string[]>();

    public readonly clear = output<void>();
    public readonly openErrorsDialog = output<void>();

    constructor() {
        toObservable(this.errors)
            .pipe(
                switchMap((errors) =>
                    errors.length > 0
                        ? timer(10_000).pipe(tap(() => this.clear.emit()))
                        : EMPTY
                ),
                takeUntilDestroyed(),
            )
            .subscribe({
                error: logError('Download errors auto-clear error'),
            });
    }
}
