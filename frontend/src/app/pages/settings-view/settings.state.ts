import { Injectable, computed, inject, signal } from '@angular/core';
import { apply, form } from '@angular/forms/signals';
import { NotificationService } from '@app/services/notifications/notification.service';
import { SettingsService } from './settings.service';
import { ReplaySubject, firstValueFrom } from 'rxjs';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { soundcloudSchema } from './sections/soundcloud-section/soundcloud.schema';
import { downloadsSchema, systemSchema } from './sections/downloads-section/downloads.schema';
import { networkSchema } from './sections/network-section/network.schema';
import { webdavSchema } from './sections/sync-section/sync.schema';
import { librarySyncSchema } from './sections/library-sync-section/library-sync.schema';
import { SettingsSaveState } from '@app/pages/settings-view/models/settings-save-state.enum';
import { SshAuthMode } from '@app/pages/settings-view/models/ssh-auth-mode.enum';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';

@Injectable({ providedIn: 'root' })
export class SettingsState {
    private readonly _api = inject(SettingsService);
    private readonly _notification = inject(NotificationService);

    private _saveQueue: Promise<void> = Promise.resolve();
    private _saveGeneration = 0;
    private _loadGeneration = 0;
    private _suspendDepth = 0;
    private readonly _loaded = signal(false);
    private readonly _saving = signal(false);
    private readonly _saveFailed = signal(false);
    private readonly _loadError = signal<string | null>(null);
    private readonly _configLoaded$ = new ReplaySubject<void>(1);

    /** True once server settings were fetched successfully. */
    public readonly loaded = this._loaded.asReadonly();
    public readonly loadError = this._loadError.asReadonly();

    /** Emits after each successful server load has been applied to the form. */
    public readonly configLoaded$ = this._configLoaded$.asObservable();

    public readonly saveState = computed<SettingsSaveState>(() => {
        if (this._saving()) {
            return SettingsSaveState.Saving;
        }

        if (this._saveFailed()) {
            return SettingsSaveState.Error;
        }

        if (this.settingsForm().dirty()) {
            return SettingsSaveState.Dirty;
        }

        return this._loaded() ? SettingsSaveState.Saved : SettingsSaveState.Idle;
    });

    public readonly settingsModel = signal<SettingsFormModel>({
        soundcloud: { profileUrl: '', syncInterval: 60, autoSync: true, cachedClientId: null },
        downloads: { outputPath: './downloads', maxConcurrent: 3, namingTemplate: '{artist} - {title}' },
        system: { limitPerPage: 100, maxRetries: 5 },
        network: { useProxy: false, proxyUrl: '', fallbackProxies: [], maxConcurrentProxies: 10 },
        adb: { autoSync: false, devices: [] },
        webdav: { baseUrl: '', remoteDir: 'vortexdl', username: '', password: '' },
        librarySync: {
            enabled: false,
            autoSync: false,
            remoteUrl: '',
            branch: 'main',
            deviceName: '',
            sshAuthMode: SshAuthMode.System,
            username: '',
            password: '',
        },
    });

    public readonly settingsForm = form(this.settingsModel, (f) => {
        apply(f.soundcloud, soundcloudSchema);
        apply(f.downloads, downloadsSchema);
        apply(f.system, systemSchema);
        apply(f.network, networkSchema);
        apply(f.webdav, webdavSchema);
        apply(f.librarySync, librarySyncSchema);
    });

    constructor() {
        this.loadSettings();
    }

    private _enqueueSave() {
        const generation = this._saveGeneration;
        this._saveQueue = this._saveQueue.then(() => this._saveSettings(generation)).catch(() => {});
    }

    private normalizePayload(payload: SettingsFormModel): SettingsFormModel {
        payload.network.proxyUrl = payload.network.proxyUrl.trim();
        return payload;
    }

    private async _saveSettings(generation: number): Promise<void> {
        if (generation !== this._saveGeneration || !this._loaded()) {
            return;
        }

        const currentForm = this.settingsForm();

        if (!currentForm.dirty()) {
            return;
        }

        if (!currentForm.valid()) {
            this._notification.error('Settings not saved: please fix the highlighted invalid fields');
            return;
        }

        const payload = this.normalizePayload(structuredClone(currentForm.value()));
        this._saveFailed.set(false);
        this._saving.set(true);

        try {
            await firstValueFrom(this._api.updateSettings(payload));
        } catch {
            // Error notification is shown by updateSettings; keep values dirty so a later trigger retries.
            this._saveFailed.set(true);
            return;
        } finally {
            this._saving.set(false);
        }

        if (generation !== this._saveGeneration) {
            // Superseded by an external sync (e.g. restore/import) — do not overwrite newer form state.
            return;
        }

        const currentPayload = this.normalizePayload(structuredClone(this.settingsForm().value()));

        if (JSON.stringify(currentPayload) === JSON.stringify(payload)) {
            this.settingsForm().reset(payload);
        } else {
            // Values changed while the request was in flight — persist the newer state as well.
            this._enqueueSave();
        }
    }

    public async loadSettings(force = false): Promise<void> {
        const loadId = ++this._loadGeneration;

        try {
            const settings = await firstValueFrom(this._api.getSettings());

            if (loadId !== this._loadGeneration) {
                return;
            }

            if (force || !this.settingsForm().dirty()) {
                this.settingsForm().reset(settings);
            }

            this._saveFailed.set(false);
            this._loadError.set(null);
            this._loaded.set(true);
            this._configLoaded$.next();
        } catch (err) {
            if (loadId !== this._loadGeneration) {
                return;
            }

            this._loadError.set(parseErrorMessage(err, 'Failed to load settings'));
        }
    }

    public saveSettings() {
        if (this._suspendDepth > 0) {
            return;
        }

        this._enqueueSave();
    }

    /**
     * Flushes pending saves to the server, suspends auto-save while the external sync/backup
     * operation runs, and resumes normal auto-save afterwards.
     */
    public async runExternalSync<T>(operation: () => Promise<T>): Promise<T> {
        this._suspendDepth++;

        try {
            while (true) {
                const pending = this._saveQueue;
                await pending;

                if (pending === this._saveQueue) {
                    break;
                }
            }

            this._saveGeneration++;
            return await operation();
        } finally {
            this._suspendDepth--;

            if (this._suspendDepth === 0) {
                this._saveGeneration++;
                this.saveSettings();
            }
        }
    }
}
