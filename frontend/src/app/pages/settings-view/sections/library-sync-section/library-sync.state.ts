import { inject, Injectable, signal } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { LibrarySyncService } from '@app/services/library-sync.service';
import { type GitConnectionTestRequest } from '@app/services/models/git-connection-test-request.type';
import { type GitConnectionTestResult } from '@app/services/models/git-connection-test-result.type';
import { GitConnectionTestStatus } from '@app/services/models/git-connection-test-status.enum';
import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';
import { type LibrarySyncStatus } from '@app/services/models/library-sync-status.type';
import { type SshKeyInfo } from '@app/services/models/ssh-key-info.type';
import { LibrarySyncRunnerService } from '@app/services/library-sync-runner.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { SettingsState } from '../../settings.state';
import { LibrarySyncDialogsService } from './library-sync-dialogs.service';

@Injectable()
export class LibrarySyncState {
    private readonly _api = inject(LibrarySyncService);
    private readonly _syncRunner = inject(LibrarySyncRunnerService);
    private readonly _settingsState = inject(SettingsState);
    private readonly _notification = inject(NotificationService);
    private readonly _dialogs = inject(LibrarySyncDialogsService);

    public readonly status = signal<LibrarySyncStatus | null>(null);
    public readonly isLoadingStatus = signal(false);
    public readonly isSyncing = signal(false);
    public readonly statusError = signal<string | null>(null);
    public readonly keyInfo = signal<SshKeyInfo | null>(null);
    public readonly isGeneratingKey = signal(false);
    public readonly isTesting = signal(false);
    public readonly testResult = signal<GitConnectionTestResult | null>(null);

    constructor() {
        this.refreshStatus();
        this.loadKeyInfo();
    }

    private async loadKeyInfo(): Promise<void> {
        try {
            this.keyInfo.set(await firstValueFrom(this._api.getSshKey()));
        } catch (err) {
            console.error('Failed to load SSH key info:', err);
        }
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

    public async generateSshKey(regenerate = false): Promise<void> {
        if (this.isGeneratingKey()) {
            return;
        }

        if (
            regenerate &&
            !(await this._dialogs.confirm({
                title: 'Generate a new SSH key?',
                message: 'The current public key will stop working on your Git server until you add the new one.',
                confirmLabel: 'Regenerate Key',
                icon: 'key',
                danger: true,
            }))
        ) {
            return;
        }

        this.isGeneratingKey.set(true);

        try {
            const info = await firstValueFrom(this._api.generateSshKey(regenerate));
            this.keyInfo.set(info);
            this._notification.success(regenerate ? 'New SSH key generated' : 'SSH key generated');
        } catch (err) {
            this._notification.error(parseErrorMessage(err, 'Failed to generate SSH key'));
        } finally {
            this.isGeneratingKey.set(false);
        }
    }

    public async copyPublicKey(): Promise<void> {
        const key = this.keyInfo()?.publicKey;

        if (!key) {
            return;
        }

        try {
            await navigator.clipboard.writeText(key);
            this._notification.success('SSH public key copied to clipboard');
        } catch (err) {
            this._notification.error(parseErrorMessage(err, 'Failed to copy SSH public key'));
        }
    }

    public async testConnection(): Promise<void> {
        if (this.isTesting()) {
            return;
        }

        const request = this.buildTestRequest();

        if (!request.remoteUrl) {
            this._notification.error('Remote URL is required for testing the connection');
            return;
        }

        this.isTesting.set(true);
        this.testResult.set(null);

        try {
            let result = await firstValueFrom(this._api.testConnection(request));

            if (
                result.status === GitConnectionTestStatus.HostKeyRequired
                || result.status === GitConnectionTestStatus.HostKeyMismatch
            ) {
                if (!(await this._dialogs.confirmHostKey(result))) {
                    this.testResult.set(result);
                    return;
                }

                await this.trustHost(result);
                result = await firstValueFrom(this._api.testConnection(request));
            }

            this.testResult.set(result);

            if (result.status === GitConnectionTestStatus.Ok) {
                this._notification.success(result.message || 'Connection successful');
            } else {
                this._notification.error(result.message || 'Connection test failed');
            }
        } catch (err) {
            const message = parseErrorMessage(err, 'Connection test failed');
            this.testResult.set({ status: GitConnectionTestStatus.Error, message });
            this._notification.error(message);
        } finally {
            this.isTesting.set(false);
        }
    }

    public async refreshStatus(): Promise<void> {
        if (this.isLoadingStatus()) {
            return;
        }

        this.isLoadingStatus.set(true);

        try {
            this.status.set(await firstValueFrom(this._api.getStatus()));
            this.statusError.set(null);
        } catch (err) {
            this.statusError.set(parseErrorMessage(err, 'Failed to load library sync status'));
        } finally {
            this.isLoadingStatus.set(false);
        }
    }

    public async syncViaGit(): Promise<void> {
        if (this.isSyncing()) {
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

        this.isSyncing.set(true);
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
                if (outcome) shouldRefresh = true;
            });
        } catch (err) {
            shouldRefresh = true;
            console.error('Git library sync failed:', err);
        } finally {
            this.isSyncing.set(false);

            if (shouldRefresh) {
                await this.refreshStatus();
            }
        }
    }
}
