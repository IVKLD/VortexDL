import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SyncAction } from '@app/pages/settings-view/models/sync-action.enum';
import { SyncProviderPayload } from '@app/pages/settings-view/models/sync-provider-payload.type';

@Injectable({ providedIn: 'root' })
export class SettingsService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public getSettings() {
        return this._http.get<SettingsFormModel>('/settings').pipe(
            withNotification(this._notification, null, 'Failed to load settings')
        );
    }

    public updateSettings(userSettings: SettingsFormModel) {
        return this._http.post('/settings', userSettings).pipe(
            withNotification(this._notification, null, 'Failed to update settings')
        );
    }

    public syncBackup(action: SyncAction, provider: SyncProviderPayload) {
        const actionLabel = action === SyncAction.Export ? 'exported' : 'imported';
        const failActionLabel = action === SyncAction.Export ? 'export' : 'import';

        return this._http.post('/settings/sync', {
            action,
            provider,
        }).pipe(
            withNotification(
                this._notification,
                `Configuration snapshot ${actionLabel} successfully`,
                `Failed to ${failActionLabel} backup`
            )
        );
    }
}
