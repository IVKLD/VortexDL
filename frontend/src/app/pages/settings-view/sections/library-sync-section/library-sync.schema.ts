import { required, schema } from '@angular/forms/signals';
import { LibrarySyncSettings } from '@app/pages/settings-view/models/library-sync-settings.type';

export const librarySyncSchema = schema<LibrarySyncSettings>((f) => {
    required(f.remoteUrl, {
        when: ({ valueOf }) => valueOf(f.enabled),
        message: 'Remote URL is required when Library Sync is enabled',
    });
    required(f.branch, {
        when: ({ valueOf }) => valueOf(f.enabled),
        message: 'Branch is required when Library Sync is enabled',
    });
});
