import { Component, input, output } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { MatTooltip } from '@angular/material/tooltip';
import { timer } from 'rxjs';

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
        timer(10_000)
            .pipe(takeUntilDestroyed())
            .subscribe(() => this.clear.emit());
    }
}
