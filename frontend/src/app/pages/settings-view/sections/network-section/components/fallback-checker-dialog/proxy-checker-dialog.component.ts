import { Component, computed, inject, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import {MatIcon} from '@angular/material/icon';
import {MatButton} from '@angular/material/button';
import {
    MatDialogClose,
    MatDialogContent,
    MatDialogTitle,
    MatDialogActions
} from '@angular/material/dialog';
import {MatTooltip} from '@angular/material/tooltip';
import {SettingsTestingService} from '@app/pages/settings-view/settings.service';
import { NotificationService } from '@app/services/notification.service';
import { parseErrorMessage } from '@shared/error-utils';
import { FixedSizeVirtualScrollStrategy, RxVirtualFor, RxVirtualScrollViewportComponent } from '@rx-angular/template/virtual-scrolling';
import { catchError, defer, EMPTY, finalize, Subject, switchMap } from 'rxjs';

export interface ProxyStatus {
    url: string;
    loading: boolean;
    valid?: boolean;
    error?: string;
}

@Component({
    selector: 'app-proxy-checker-dialog',
    imports: [
        MatIcon, MatButton,
        MatDialogTitle, MatDialogContent, MatDialogActions, MatDialogClose,
        MatTooltip, RxVirtualScrollViewportComponent, RxVirtualFor, FixedSizeVirtualScrollStrategy
    ],
    templateUrl: './proxy-checker-dialog.component.html',
    styleUrl: './proxy-checker-dialog.component.scss',
})
export class ProxyCheckerDialogComponent {
    private readonly _testingService = inject(SettingsTestingService);
    private readonly _notification = inject(NotificationService);
    private readonly _startTest$ = new Subject<string[]>();

    protected readonly importStatuses = signal<ProxyStatus[]>([]);
    protected readonly workingProxies = signal<string[]>([]);
    protected readonly isTesting = signal<boolean>(false);
    protected readonly copied = signal<boolean>(false);

    public readonly pastedText = signal<string>('');

    public readonly parsedProxies = computed(() => parseProxies(this.pastedText()));

    public readonly invalidProxies = computed(() => {
        const text = this.pastedText();
        if (!text) return [];
        const lines = text.split(/[\n,;]+/).map(l => l.trim()).filter(l => l.length > 0);
        return lines.filter(l => !/^(http|https|socks4|socks4a|socks5|socks5h):\/\/[^/\s]+\/?$/i.test(l));
    });

    public readonly checkingCount = computed(() => this.importStatuses().filter(s => s.loading).length);

    constructor() {
        this._startTest$
            .pipe(
                switchMap((proxies) =>
                    defer(() => {
                        this.isTesting.set(true);
                        this.workingProxies.set([]);
                        this.importStatuses.set(proxies.map(url => ({ url, loading: true })));

                        return this._testingService.testProxy(proxies);
                    }).pipe(
                        catchError((err) => {
                            const message = parseErrorMessage(err, 'Proxy verification failed');
                            this._notification.error(message);
                            this.importStatuses.update(statuses =>
                                statuses.map(s => s.loading ? {
                                    ...s,
                                    loading: false,
                                    valid: false,
                                    error: message,
                                } : s)
                            );
                            return EMPTY;
                        }),
                        finalize(() => this.isTesting.set(false)),
                    )
                ),
                takeUntilDestroyed(),
            )
            .subscribe((result) => {
                this.importStatuses.update(statuses =>
                    statuses.map(s => s.url === result.url ? {
                        ...s,
                        loading: false,
                        valid: result.valid,
                        error: result.error || undefined
                    } : s)
                );
                if (result.valid) this.workingProxies.update(prev => [...prev, result.url]);
            });
    }

    private _fallbackCopy(text: string): boolean {
        const textarea = document.createElement('textarea');
        textarea.value = text;
        textarea.style.position = 'fixed';
        textarea.style.opacity = '0';
        document.body.appendChild(textarea);
        textarea.select();
        try {
            return document.execCommand('copy');
        } catch {
            return false;
        } finally {
            textarea.remove();
        }
    }

    protected onTextChange(event: Event): void {
        if (event.target instanceof HTMLTextAreaElement) this.pastedText.set(event.target.value);
    }

    protected testAll(): void {
        const proxies = this.parsedProxies();
        if (proxies.length > 0) {
            this._startTest$.next(proxies);
        }
    }

    protected copyToClipboard(): void {
        const text = this.workingProxies().join('\n');
        if (!text) return;

        const markCopied = () => {
            this.copied.set(true);
            setTimeout(() => this.copied.set(false), 2000);
        };

        const clipboard = navigator.clipboard;
        if (clipboard && typeof clipboard.writeText === 'function') {
            clipboard.writeText(text).then(markCopied, () => {
                if (this._fallbackCopy(text)) markCopied();
            });
            return;
        }

        if (this._fallbackCopy(text)) markCopied();
    }
}

const parseProxies = (text: string): string[] => {
    if (!text) return [];
    const lines = text.split(/[\n,;]+/).map(l => l.trim()).filter(l => l.length > 0);
    const valid = lines.filter(l => /^(http|https|socks4|socks4a|socks5|socks5h):\/\/[^/\s]+\/?$/i.test(l));
    return Array.from(new Set(valid));
}
