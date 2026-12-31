import { computed, inject, Injectable, signal } from '@angular/core';
import { form } from '@angular/forms/signals';
import { SettingsService } from '../../settings.service';
import { SettingsState } from '../../settings.state';
import { SyncAction } from '@app/pages/settings-view/models/sync-action.enum';
import { SyncProviderPayload } from '@app/pages/settings-view/models/sync-provider-payload.type';
import { SyncProviderType } from '@app/pages/settings-view/models/sync-provider-type.enum';
import { firstValueFrom } from 'rxjs';
import { localPathSchema, restoreUrlSchema } from './sync.schema';

@Injectable()
export class SyncState {
    private readonly _api = inject(SettingsService);
    private readonly _settingsState = inject(SettingsState);

    public readonly isExporting = signal(false);
    public readonly isImporting = signal(false);
    public readonly selectedProvider = signal<SyncProviderType>(SyncProviderType.WebDav);
    public readonly localPath = signal<string>('');
    public readonly restoreUrl = signal<string>('');
    public readonly restoreToken = signal<string>('');

    public readonly localPathForm = form(this.localPath, localPathSchema);
    public readonly restoreUrlForm = form(this.restoreUrl, restoreUrlSchema);
    public readonly restoreTokenForm = form(this.restoreToken);

    public readonly canExport = computed(() => {
        if (this.isExporting() || this.isImporting()) return false;
        if (this.selectedProvider() === SyncProviderType.Url) return false;
        return this.isCurrentProviderValid();
    });

    public readonly canImport = computed(() => {
        if (this.isExporting() || this.isImporting()) return false;
        return this.isCurrentProviderValid();
    });

    private isCurrentProviderValid(): boolean {
        switch (this.selectedProvider()) {
            case SyncProviderType.WebDav: {
                const webdav = this._settingsState.settingsForm.webdav;
                const val = webdav().value();
                return (
                    webdav().valid() &&
                    val.baseUrl.trim().length > 0 &&
                    val.username.trim().length > 0 &&
                    val.password.trim().length > 0
                );
            }

            case SyncProviderType.Local:
                return this.localPathForm().valid() && this.localPath().trim().length > 0;
            case SyncProviderType.Url:
                return this.restoreUrlForm().valid() && this.restoreUrl().trim().length > 0;
        }
    }

    private getProviderPayload(): SyncProviderPayload | null {
        switch (this.selectedProvider()) {
            case SyncProviderType.WebDav: {
                const f = this._settingsState.settingsForm.webdav;
                return {
                    webDav: {
                        baseUrl: f.baseUrl().value().trim(),
                        remoteDir: f.remoteDir().value().trim(),
                        username: f.username().value(),
                        password: f.password().value(),
                    },
                };
            }

            case SyncProviderType.Local:
                return {
                    local: {
                        path: this.localPath().trim(),
                    },
                };

            case SyncProviderType.Url: {
                const token = this.restoreToken().trim();
                return {
                    url: {
                        url: this.restoreUrl().trim(),
                        ...(token ? { token } : {}),
                    },
                };
            }
        }
    }

    private async runBackup(action: SyncAction): Promise<void> {
        const canRun = action === SyncAction.Export ? this.canExport() : this.canImport();
        if (!canRun) return;
        const payload = this.getProviderPayload();
        if (!payload) return;

        const busy = action === SyncAction.Export ? this.isExporting : this.isImporting;
        busy.set(true);

        try {
            await this._settingsState.runExternalSync(async () => {
                try {
                    await firstValueFrom(this._api.syncBackup(action, payload));

                    if (action === SyncAction.Import) {
                        // Reload settings inside the same auto-save pause so we never overwrite the import.
                        await this._settingsState.loadSettings(true);
                    }
                } catch {
                    // Error notification is shown by syncBackup; never rethrow into click handlers.
                }
            });
        } catch {
            // Ignore unexpected failures so click handlers never surface unhandled rejections.
        } finally {
            busy.set(false);
        }
    }

    public exportBackup(): Promise<void> {
        return this.runBackup(SyncAction.Export);
    }

    public importBackup(): Promise<void> {
        return this.runBackup(SyncAction.Import);
    }
}
