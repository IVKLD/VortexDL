import { Component, inject, input, signal } from '@angular/core';
import {MatIcon} from '@angular/material/icon';
import {MatIconButton} from '@angular/material/button';
import {MatTooltip} from '@angular/material/tooltip';
import {MatDialog} from '@angular/material/dialog';
import {FieldTree} from "@angular/forms/signals";
import {MatDivider} from "@angular/material/list";
import {filter} from "rxjs";
import { HttpErrorResponse } from '@angular/common/http';
import {
    ProxyCheckerDialogComponent
} from "@app/pages/settings-view/sections/network-section/components/fallback-checker-dialog/proxy-checker-dialog.component";
import { NetworkSettings } from '@app/pages/settings-view/models/network-settings.type';
import {SettingsTestingService} from "@app/pages/settings-view/settings-testing.service";
import {SettingsState} from "@app/pages/settings-view/settings.state";
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { type ProxyStatus } from '@app/pages/settings-view/sections/network-section/models/proxy-status.type';
import { proxyStatusLoading } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-loading.util';
import { proxyStatusFromResult } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-result.util';
import { proxyStatusError } from '@app/pages/settings-view/sections/network-section/utils/proxy-status-error.util';
import { ProxyStatusBadgeComponent } from '@app/pages/settings-view/sections/network-section/components/proxy-status-badge/proxy-status-badge.component';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-fallback-proxies',
    imports: [
        MatIcon, MatIconButton, MatTooltip, MatDivider, ProxyStatusBadgeComponent, EmptyPaneComponent
    ],
    templateUrl: './fallback-proxies.component.html',
    styleUrl: './fallback-proxies.component.scss',
})
export class FallbackProxiesComponent {
    private readonly _testingService = inject(SettingsTestingService);
    private readonly _dialog = inject(MatDialog);
    private readonly _settingsState = inject(SettingsState);
    public readonly form = input.required<FieldTree<NetworkSettings>>();

    public readonly proxyStatuses = signal<Record<string, ProxyStatus>>({});
    public readonly isTestingAll = signal<boolean>(false);

    get hasFailedProxies(): boolean {
        const current = this.form().fallbackProxies().value() || [];
        return current.some((p: string) => this.proxyStatuses()[p]?.valid === false);
    }

    remove(proxy: string) {
        const current = this.form().fallbackProxies().value() || [];
        this.form().fallbackProxies().value.set(current.filter((p: string) => p !== proxy));
        this.form().fallbackProxies().markAsDirty();

        this.proxyStatuses.update(prev => {
            const next = {...prev};
            delete next[proxy];
            return next;
        });

        this._settingsState.saveSettings();
    }

    openProxyChecker() {
        const dialogRef = this._dialog.open(ProxyCheckerDialogComponent, {
            width: '900px',
            maxWidth: '100%',
            autoFocus: 'textarea',
        });

        dialogRef
            .afterClosed()
            .pipe(filter((u): u is string[] => u !== undefined))
            .subscribe({
                next: (workingProxies: string[]) => {
                    if (workingProxies.length > 0) {
                        const current = this.form().fallbackProxies().value() || [];
                        const next = Array.from(new Set([...current, ...workingProxies]));
                        this.form().fallbackProxies().value.set(next);
                        this.form().fallbackProxies().markAsDirty();

                        this.proxyStatuses.update(prev => {
                            const updated = {...prev};

                            for (const p of workingProxies) {
                                updated[p] = proxyStatusFromResult({url: p, valid: true});
                            }

                            return updated;
                        });
                        this._settingsState.saveSettings();
                    }
                },
                error: logError('Proxy checker dialog error'),
            });
    }

    testIndividualProxy(proxy: string) {
        this.proxyStatuses.update(prev => ({
            ...prev,
            [proxy]: proxyStatusLoading(proxy)
        }));

        this._testingService.testProxy([proxy]).subscribe({
            next: (result) => this.proxyStatuses.update(prev => ({
                    ...prev,
                    [proxy]: proxyStatusFromResult(result)
                })),
            error: (err: HttpErrorResponse | Error) => {
                const errorDetail = parseErrorMessage(err, 'Verification failed');
                this.proxyStatuses.update(prev => ({
                    ...prev,
                    [proxy]: proxyStatusError(proxy, errorDetail)
                }));
            }
        });
    }

    testAllProxies() {
        const proxies = this.form().fallbackProxies().value() || [];
        if (proxies.length === 0) return;

        this.isTestingAll.set(true);

        for (const proxy of proxies) {
            this.proxyStatuses.update(prev => ({
                ...prev,
                [proxy]: proxyStatusLoading(proxy)
            }));
        }

        this._testingService.testProxy(proxies).subscribe({
            next: (result) => this.proxyStatuses.update(prev => ({
                    ...prev,
                    [result.url]: proxyStatusFromResult(result)
                })),
                error: (err: HttpErrorResponse | Error) => {
                    const errorDetail = parseErrorMessage(err, 'Verification failed');

                    for (const proxy of proxies) {
                        if (this.proxyStatuses()[proxy]?.loading) {
                            this.proxyStatuses.update(prev => ({
                                ...prev,
                                [proxy]: proxyStatusError(proxy, errorDetail)
                            }));
                        }
                    }

                    this.isTestingAll.set(false);
                },
                complete: () => this.isTestingAll.set(false)
            });
    }

    pruneFailedActive() {
        const current = this.form().fallbackProxies().value() || [];
        const next = current.filter((p: string) => this.proxyStatuses()[p]?.valid !== false);
        this.form().fallbackProxies().value.set(next);
        this.form().fallbackProxies().markAsDirty();
        this._settingsState.saveSettings();
    }

    clearAllActive() {
        this.form().fallbackProxies().value.set([]);
        this.form().fallbackProxies().markAsDirty();
        this.proxyStatuses.set({});
        this._settingsState.saveSettings();
    }
}
