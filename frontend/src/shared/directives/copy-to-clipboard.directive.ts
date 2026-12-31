import { DestroyRef, Directive, inject, input, signal } from '@angular/core';
import { copyTextToClipboard } from '@shared/utils/copy-text-to-clipboard.util';

@Directive({
    selector: '[appCopyToClipboard]',
    exportAs: 'copyToClipboard',
    host: {
        '(click)': 'copy()',
    },
})
export class CopyToClipboardDirective {
    private readonly _destroyRef = inject(DestroyRef);

    public readonly text = input.required<string>({ alias: 'appCopyToClipboard' });
    private _resetTimer: ReturnType<typeof setTimeout> | undefined;
    public readonly copied = signal(false);

    constructor() {
        this._destroyRef.onDestroy(() => {
            if (this._resetTimer !== undefined) clearTimeout(this._resetTimer);
        });
    }

    private markCopied() {
        if (this._resetTimer !== undefined) clearTimeout(this._resetTimer);

        this.copied.set(true);
        this._resetTimer = setTimeout(() => this.copied.set(false), 2000);
    }

    public async copy(): Promise<void> {
        const text = this.text();
        if (!text) return;

        if (await copyTextToClipboard(text)) this.markCopied();
    }
}
