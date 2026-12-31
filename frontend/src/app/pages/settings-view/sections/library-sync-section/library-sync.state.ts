import { inject, Injectable, signal } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notification.service';
import { LibrarySyncService } from '@app/services/library-sync.service';
import { type GitConnectionTestRequest } from '@app/services/models/git-connection-test-request.type';
import { type GitConnectionTestResult } from '@app/services/models/git-connection-test-result.type';
import { type LibrarySyncStatus } from '@app/services/models/library-sync-status.type';
import { type Resolution } from '@app/services/models/resolution.type';
import { type SshKeyInfo } from '@app/services/models/ssh-key-info.type';
import { ConfirmDialogComponent } from '@shared/components/dialogs/confirm/confirm-dialog.component';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { SshHostKeyDialogComponent } from '@shared/components/dialogs/ssh-host-key/ssh-host-key-dialog.component';
import { type SshHostKeyDialogData } from '@shared/components/dialogs/ssh-host-key/models/ssh-host-key-dialog-data.type';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { SettingsState } from '../../settings.state';

@Injectable()
export class LibrarySyncState {
    private readonly _api = inject(LibrarySyncService);
    private readonly _settingsState = inject(SettingsState);
    private readonly _notification = inject(NotificationService);
    private readonly _dialog = inject(MatDialog);

    public readonly status = signal<LibrarySyncStatus | null>(null);
    public readonly isLoadingStatus = signal(false);
    public readonly isSyncing = signal(false);
    public readonly statusError = signal<string | null>(null);
    public readonly keyInfo = signal<SshKeyInfo | null>(null);
    public readonly isGeneratingKey = signal(false);
    public readonly isTesting = signal(false);
    public readonly testResult = signal<GitConnectionTestResult | null>(null);

    constructor() {
        void this.refreshStatus();
        void this.loadKeyInfo();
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
            sshAuthMode: form.sshAuthMode().value() || 'system',
            username: form.username().value(),
            password: form.password().value(),
        };
    }

    private async confirmDialog(data: ConfirmDialogData): Promise<boolean> {
        const dialogRef = this._dialog.open<ConfirmDialogComponent, ConfirmDialogData, boolean>(
            ConfirmDialogComponent,
            { data, width: '480px', maxWidth: '95vw' }
        );
        return Boolean(await firstValueFrom(dialogRef.afterClosed()));
    }

    private async confirmHostKey(result: GitConnectionTestResult): Promise<boolean> {
        const data: SshHostKeyDialogData = {
            mode: result.status === 'hostKeyMismatch' ? 'mismatch' : 'new',
            host: result.host ?? '',
            port: result.port ?? 22,
            keyType: result.keyType ?? 'unknown',
            fingerprint: result.fingerprint ?? '',
            expectedFingerprint: result.expectedFingerprint,
        };
        const dialogRef = this._dialog.open<SshHostKeyDialogComponent, SshHostKeyDialogData, boolean>(
            SshHostKeyDialogComponent,
            { data, width: '600px', maxWidth: '95vw', maxHeight: '90vh' }
        );
        return Boolean(await firstValueFrom(dialogRef.afterClosed()));
    }

    private async trustHost(result: GitConnectionTestResult): Promise<void> {
        await firstValueFrom(
            this._api.trustSshHost({
                host: result.host ?? '',
                port: result.port ?? 22,
                fingerprint: result.fingerprint ?? '',
                replace: result.status === 'hostKeyMismatch',
            })
        );
    }

    public async generateSshKey(regenerate = false): Promise<void> {
        if (this.isGeneratingKey()) {
            return;
        }
        if (
            regenerate &&
            !(await this.confirmDialog({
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
            if (result.status === 'hostKeyRequired' || result.status === 'hostKeyMismatch') {
                if (!(await this.confirmHostKey(result))) {
                    this.testResult.set(result);
                    return;
                }
                await this.trustHost(result);
                result = await firstValueFrom(this._api.testConnection(request));
            }

            this.testResult.set(result);
            if (result.status === 'ok') {
                this._notification.success(result.message || 'Connection successful');
            } else {
                this._notification.error(result.message || 'Connection test failed');
            }
        } catch (err) {
            const message = parseErrorMessage(err, 'Connection test failed');
            this.testResult.set({ status: 'error', message });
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
                const plan = await firstValueFrom(this._api.planGit());
                let resolutions: Record<string, Resolution> = {};

                if (plan.conflicts.length > 0) {
                    const localDeviceName = this.status()?.deviceName
                        || this._settingsState.settingsForm.librarySync.deviceName().value().trim()
                        || undefined;
                    const chosen = await this._api.resolveConflicts(
                        plan.conflicts, plan.peerName || remoteUrl, localDeviceName
                    );
                    if (!chosen) {
                        return;
                    }
                    resolutions = chosen;
                }

                const outcome = await firstValueFrom(this._api.applyGit({ resolutions }));
                shouldRefresh = true;

                if (outcome.status === 'conflicts') {
                    this._notification.error(
                        outcome.message ||
                            `Synchronization completed with ${outcome.conflicts.length} unresolved conflict(s)`
                    );
                } else {
                    this._notification.success(outcome.message || 'Library synchronized successfully');
                }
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
