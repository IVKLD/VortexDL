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
import {SettingsTestingService} from '@app/pages/settings-view/settings-testing.service';
import { NotificationService } from '@app/services/notifications/notification.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { isValidProxyUrl } from '@app/pages/settings-view/sections/network-section/utils/is-valid-proxy-url.util';
import { parseProxies } from '@app/pages/settings-view/sections/network-section/utils/parse-proxies.util';
import { splitProxyLines } from '@app/pages/settings-view/sections/network-section/utils/split-proxy-lines.util';
import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';
import { proxyStatusLoading } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-loading.util';
import { proxyStatusFromResult } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-result.util';
import { proxyStatusError } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-error.util';
import { ProxyStatusBadgeComponent } from '@app/pages/settings-view/sections/network-section/components/proxy-status-badge/proxy-status-badge.component';
import { FixedSizeVirtualScrollStrategy, RxVirtualFor, RxVirtualScrollViewportComponent } from '@rx-angular/template/virtual-scrolling';
import { catchError, defer, EMPTY, finalize, Subject, switchMap } from 'rxjs';
import { CopyToClipboardDirective } from '@shared/directives/copy-to-clipboard.directive';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-proxy-checker-dialog',
    imports: [
        MatIcon, MatButton,
        MatDialogTitle, MatDialogContent, MatDialogActions, MatDialogClose,
        ProxyStatusBadgeComponent, RxVirtualScrollViewportComponent, RxVirtualFor, FixedSizeVirtualScrollStrategy,
        CopyToClipboardDirective,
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
    protected readonly proxyLines = computed(() => splitProxyLines(this.pastedText()));

    public readonly pastedText = signal<string>('');

    public readonly parsedProxies = computed(() => parseProxies(this.proxyLines()));

    public readonly invalidProxies = computed(() =>
        this.proxyLines().filter((line) => !isValidProxyUrl(line))
    );

    public readonly checkingCount = computed(() => this.importStatuses().filter(s => s.loading).length);

    constructor() {
        this._startTest$
            .pipe(
                switchMap((proxies) =>
                    defer(() => {
                        this.isTesting.set(true);
                        this.workingProxies.set([]);
                        this.importStatuses.set(proxies.map((url) => proxyStatusLoading(url)));

                        return this._testingService.testProxy(proxies);
                    }).pipe(
                        catchError((err) => {
                            const message = parseErrorMessage(err, 'Proxy verification failed');
                            this._notification.error(message);
                            this.importStatuses.update(statuses =>
                                statuses.map(s => s.loading ? proxyStatusError(s.url, message) : s)
                            );
                            return EMPTY;
                        }),
                        finalize(() => this.isTesting.set(false)),
                    )
                ),
                takeUntilDestroyed(),
            )
            .subscribe({
                next: (result) => {
                    this.importStatuses.update(statuses =>
                        statuses.map(s => s.url === result.url ? proxyStatusFromResult(result) : s)
                    );
                    if (result.valid) this.workingProxies.update(prev => [...prev, result.url]);
                },
                error: logError('Proxy checker test error'),
            });
    }

    protected onTextChange(event: Event) {
        if (event.target instanceof HTMLTextAreaElement) this.pastedText.set(event.target.value);
    }

    protected testAll() {
        const proxies = this.parsedProxies();

        if (proxies.length > 0) {
            this._startTest$.next(proxies);
        }
    }
}
