import { inject, Injectable, signal } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { LibrarySyncService } from '@app/services/library-sync/library-sync.service';
import { type SshKeyInfo } from '@app/services/library-sync/models/ssh-key-info.type';
import { copyTextToClipboard } from '@shared/utils/copy-text-to-clipboard.util';
import { LibrarySyncDialogsService } from './library-sync-dialogs.service';

@Injectable()
export class LibrarySyncKeyState {
    private readonly _api = inject(LibrarySyncService);
    private readonly _notification = inject(NotificationService);
    private readonly _dialogs = inject(LibrarySyncDialogsService);
    private readonly _keyInfo = signal<SshKeyInfo | null>(null);
    private readonly _isGeneratingKey = signal(false);

    public readonly keyInfo = this._keyInfo.asReadonly();
    public readonly isGeneratingKey = this._isGeneratingKey.asReadonly();

    constructor() {
        this.loadKeyInfo();
    }

    private async loadKeyInfo(): Promise<void> {
        try {
            this._keyInfo.set(await firstValueFrom(this._api.getSshKey()));
        } catch (err) {
            console.error('Failed to load SSH key info:', err);
        }
    }

    public async generateSshKey(regenerate = false): Promise<void> {
        if (this._isGeneratingKey()) {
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

        this._isGeneratingKey.set(true);

        try {
            const info = await firstValueFrom(this._api.generateSshKey(regenerate));
            this._keyInfo.set(info);
        } catch (err) {
            console.error('Failed to generate SSH key:', err);
        } finally {
            this._isGeneratingKey.set(false);
        }
    }

    public async copyPublicKey(): Promise<void> {
        const key = this._keyInfo()?.publicKey;
        if (!key) return;

        if (await copyTextToClipboard(key)) {
            this._notification.success('SSH public key copied to clipboard');
            return;
        }

        this._notification.error('Failed to copy SSH public key');
    }
}
