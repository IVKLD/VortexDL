import { DestroyRef, inject, Injectable, signal } from '@angular/core';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { LibrarySyncService } from '@app/services/library-sync/library-sync.service';
import { type GitConnectionTestRequest } from '@app/services/library-sync/models/git-connection-test-request.type';
import { type GitConnectionTestResult } from '@app/services/library-sync/models/git-connection-test-result.type';
import { GitConnectionTestStatus } from '@app/services/library-sync/models/git-connection-test-status.enum';
import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';
import { type LibrarySyncStatus } from '@app/services/library-sync/models/library-sync-status.type';
import { LibrarySyncRunnerService } from '@app/services/library-sync/library-sync-runner.service';
import { MusicLibraryState } from '@app/services/library/music-library.state';
import { SyncOutcomeStatus } from '@app/services/library-sync/models/sync-outcome-status.enum';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { logError } from '@shared/utils/log-error.util';
import { SettingsState } from '../../settings.state';
import { LibrarySyncDialogsService } from './library-sync-dialogs.service';

@Injectable()
export class LibrarySyncState {
    private readonly _api = inject(LibrarySyncService);
    private readonly _syncRunner = inject(LibrarySyncRunnerService);
    private readonly _settingsState = inject(SettingsState);
    private readonly _notification = inject(NotificationService);
    private readonly _dialogs = inject(LibrarySyncDialogsService);
    private readonly _tracksState = inject(MusicLibraryState);
    private readonly _destroyRef = inject(DestroyRef);
    private readonly _status = signal<LibrarySyncStatus | null>(null);
    private readonly _isLoadingStatus = signal(false);
    private readonly _isSyncing = signal(false);
    private readonly _statusError = signal<string | null>(null);
    private readonly _isTesting = signal(false);
    private readonly _testResult = signal<GitConnectionTestResult | null>(null);

    public readonly status = this._status.asReadonly();
    public readonly isLoadingStatus = this._isLoadingStatus.asReadonly();
    public readonly isSyncing = this._isSyncing.asReadonly();
    public readonly statusError = this._statusError.asReadonly();
    public readonly isTesting = this._isTesting.asReadonly();
    public readonly testResult = this._testResult.asReadonly();

    constructor() {
        this.refreshStatus();
    }

    private buildTestRequest(): GitConnectionTestRequest {
        const form = this._settingsState.settingsForm.librarySync;
        return {
            remoteUrl: form.remoteUrl().value().trim(),
            sshAuthMode: form.sshAuthMode().value() || SshAuthMode.System,
            username: form.username().value(),
            password: form.password().value(),
        };
    }

    private requestConnectionTest(request: GitConnectionTestRequest): Promise<GitConnectionTestResult> {
        return firstValueFrom(this._api.testConnection(request));
    }

    private isHostKeyPending(result: GitConnectionTestResult): boolean {
        return result.status === GitConnectionTestStatus.HostKeyRequired
            || result.status === GitConnectionTestStatus.HostKeyMismatch;
    }

    private async trustHost(result: GitConnectionTestResult): Promise<void> {
        await firstValueFrom(
            this._api.trustSshHost({
                host: result.host ?? '',
                port: result.port ?? 22,
                fingerprint: result.fingerprint ?? '',
                replace: result.status === GitConnectionTestStatus.HostKeyMismatch,
            })
        );
    }

    private refreshTracks(): void {
        this._tracksState
            .refresh()
            .pipe(takeUntilDestroyed(this._destroyRef))
            .subscribe({
                error: logError('Failed to refresh tracks'),
            });
    }

    public async testConnection(): Promise<void> {
        if (this._isTesting()) {
            return;
        }

        const request = this.buildTestRequest();

        if (!request.remoteUrl) {
            this._notification.error('Remote URL is required for testing the connection');
            return;
        }

        this._isTesting.set(true);
        this._testResult.set(null);

        try {
            let result = await this.requestConnectionTest(request);
            const hostKeyPending = this.isHostKeyPending(result);

            if (hostKeyPending && !(await this._dialogs.confirmHostKey(result))) {
                this._testResult.set(result);
                return;
            }

            if (hostKeyPending) {
                await this.trustHost(result);
                result = await this.requestConnectionTest(request);
            }

            this._testResult.set(result);

            if (result.status === GitConnectionTestStatus.Ok) {
                this._notification.success(result.message || 'Connection successful');
            } else {
                this._notification.error(result.message || 'Connection test failed');
            }
        } catch (err) {
            const message = parseErrorMessage(err, 'Connection test failed');
            this._testResult.set({ status: GitConnectionTestStatus.Error, message });
        } finally {
            this._isTesting.set(false);
        }
    }

    public async refreshStatus(): Promise<void> {
        if (this._isLoadingStatus()) {
            return;
        }

        this._isLoadingStatus.set(true);

        try {
            this._status.set(await firstValueFrom(this._api.getStatus()));
            this._statusError.set(null);
        } catch (err) {
            this._statusError.set(parseErrorMessage(err, 'Failed to load library sync status'));
        } finally {
            this._isLoadingStatus.set(false);
        }
    }

    public async syncViaGit(): Promise<void> {
        if (this._isSyncing()) {
            return;
        }

        if (!this._settingsState.settingsForm().valid()) {
            this._notification.error('Settings not saved: please fix the highlighted invalid fields');
            return;
        }

        const remoteUrl = this._settingsState.settingsForm.librarySync.remoteUrl().value().trim();

        if (!remoteUrl) {
            this._notification.error('Remote URL is required for Git library sync');
            return;
        }

        this._isSyncing.set(true);
        let shouldRefresh = false;

        try {
            this._settingsState.saveSettings();

            await this._settingsState.runExternalSync(async () => {
                const outcome = await this._syncRunner.run({
                    plan: this._api.planGit(),
                    apply: (resolutions) => this._api.applyGit({ resolutions }),
                    peerFallback: remoteUrl,
                    localDeviceName: () =>
                        this.status()?.deviceName
                        || this._settingsState.settingsForm.librarySync.deviceName().value().trim()
                        || undefined,
                    successFallback: 'Library synchronized successfully',
                    conflictFallback: (count) =>
                        `Synchronization completed with ${count} unresolved conflict(s)`,
                });

                if (!outcome) return;

                shouldRefresh = true;

                if (outcome.status !== SyncOutcomeStatus.Conflicts) {
                    this.refreshTracks();
                }
            });
        } catch (err) {
            shouldRefresh = true;
            console.error('Git library sync failed:', err);
        } finally {
            this._isSyncing.set(false);

            if (shouldRefresh) {
                await this.refreshStatus();
            }
        }
    }
}
