import { inject, Injectable, signal } from '@angular/core';
import { NotificationService } from '@app/services/notifications/notification.service';
import { SettingsService } from '@app/pages/settings-view/settings.service';
import { TrackActionsService } from '@app/services/library/track-actions.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';

@Injectable({ providedIn: 'root' })
export class SoundcloudSyncService {
    private readonly _settings = inject(SettingsService);
    private readonly _notification = inject(NotificationService);
    private readonly _actions = inject(TrackActionsService);
    private readonly _syncing = signal(false);

    public readonly isSyncing = this._syncing.asReadonly();

    public syncProfile() {
        if (this._syncing()) return;

        this._syncing.set(true);
        this._settings.getSettings().subscribe({
            next: (settings) => {
                const profileUrl = settings.soundcloud.profileUrl?.trim() || '';

                if (!profileUrl) {
                    this._notification.error('Please configure SoundCloud URL in settings first');
                    this._syncing.set(false);
                    return;
                }

                this._actions.downloadFromUrl(profileUrl, {
                    errorMessage: 'Sync failed',
                    onSettled: () => this._syncing.set(false),
                });
            },
            error: (err) => {
                this._syncing.set(false);
                this._notification.error(parseErrorMessage(err, 'Failed to load settings'));
            },
        });
    }
}
