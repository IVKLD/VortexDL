import { TestBed } from '@angular/core/testing';
import { NotificationType } from '@app/services/models/notification-type.enum';
import { SyncProviderType } from '@app/pages/settings-view/models/sync-provider-type.enum';
import { initSettingsFlow, makeSettings, settle } from './settings.flow.harness';

describe('Settings flow: import/export sync provider contract', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('import drains pending saves, suspends autosave during the operation, and never writes imported state back', async () => {
        const { http, settingsState, syncState, messages, setMaxConcurrent } = await initSettingsFlow();
        setMaxConcurrent(7);
        settingsState.saveSettings();
        await settle();
        const pendingSave = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(pendingSave.request.body.downloads.maxConcurrent).toBe(7);

        syncState.selectedProvider.set(SyncProviderType.Local);
        syncState.localPath.set('  /tmp/snapshot.json  ');
        expect(syncState.canImport()).toBe(true);
        const importPromise = syncState.importBackup();
        await settle();
        expect(syncState.isImporting()).toBe(true);
        expect(syncState.canImport()).toBe(false);
        http.expectNone('/api/settings/sync');

        pendingSave.flush({});
        await settle();
        const syncReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync');
        expect(syncReq.request.body).toEqual({
            action: 'import',
            provider: { local: { path: '/tmp/snapshot.json' } },
        });

        // Focusout edits during the import must not produce an auto-save POST.
        settingsState.settingsForm.downloads.namingTemplate().value.set('{title} - {artist}');
        settingsState.settingsForm.downloads.namingTemplate().markAsDirty();
        settingsState.saveSettings();
        await settle();
        http.expectNone('/api/settings');

        const imported = makeSettings({
            downloads: { outputPath: '/imported', maxConcurrent: 42, namingTemplate: '{title} - {artist}' },
            system: { limitPerPage: 55, maxRetries: 5 },
            webdav: {
                baseUrl: 'https://imported.example.com',
                remoteDir: 'vortexdl',
                username: 'imported-user',
                password: 'imported-pass',
            },
        });
        syncReq.flush({});
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(structuredClone(imported));
        await importPromise;
        await settle();

        expect(syncState.isImporting()).toBe(false);
        expect(syncState.canImport()).toBe(true);
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(42);
        expect(settingsState.settingsForm.system.limitPerPage().value()).toBe(55);
        expect(settingsState.settingsForm().dirty()).toBe(false);
        expect(messages(NotificationType.Success)).toContain('Configuration snapshot imported successfully');
        http.verify();
    });

    it('enforces provider payload contract for export/import and recovers after sync errors', async () => {
        const { http, settingsState, syncState, messages } = await initSettingsFlow();

        // Invalid local paths never reach the API.
        syncState.selectedProvider.set(SyncProviderType.Local);
        syncState.localPath.set('../escape.json');
        expect(syncState.canExport()).toBe(false);
        expect(syncState.canImport()).toBe(false);
        await syncState.exportBackup();
        await syncState.importBackup();
        await settle();
        http.expectNone('/api/settings/sync');

        syncState.selectedProvider.set(SyncProviderType.WebDav);
        const webdav = settingsState.settingsForm.webdav;
        webdav.baseUrl().value.set('  https://dav.example.com  ');
        webdav.remoteDir().value.set('  backups  ');
        webdav.username().value.set('user');
        webdav.password().value.set('pass');
        settingsState.settingsForm().reset(settingsState.settingsForm().value());
        expect(syncState.canExport()).toBe(true);

        const exportPromise = syncState.exportBackup();
        await settle();
        const exportReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync');
        expect(exportReq.request.body).toEqual({
            action: 'export',
            provider: {
                webDav: {
                    baseUrl: 'https://dav.example.com',
                    remoteDir: 'backups',
                    username: 'user',
                    password: 'pass',
                },
            },
        });
        exportReq.flush({});
        await exportPromise;
        await settle();
        expect(syncState.isExporting()).toBe(false);
        expect(messages(NotificationType.Success)).toContain('Configuration snapshot exported successfully');

        syncState.selectedProvider.set(SyncProviderType.Url);
        syncState.restoreUrl.set('  https://example.com/snap.json  ');
        syncState.restoreToken.set('secret-token');
        expect(syncState.canExport()).toBe(false);

        const failedImport = syncState.importBackup();
        await settle();
        const failReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync');
        expect(failReq.request.body).toEqual({
            action: 'import',
            provider: { url: { url: 'https://example.com/snap.json', token: 'secret-token' } },
        });
        failReq.flush(
            { error: 'Remote resource not found', code: 'NOT_FOUND' },
            { status: 404, statusText: 'Not Found' },
        );
        await failedImport;
        await settle();
        expect(syncState.isImporting()).toBe(false);
        expect(syncState.canImport()).toBe(true);
        expect(messages(NotificationType.Error)).toContain('Remote resource not found [NOT_FOUND]');
        http.expectNone('/api/settings');

        // Empty token must be omitted from the payload; retry succeeds and forces a reload.
        syncState.restoreToken.set('   ');
        const okImport = syncState.importBackup();
        await settle();
        const okReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync');
        expect(okReq.request.body).toEqual({
            action: 'import',
            provider: { url: { url: 'https://example.com/snap.json' } },
        });
        okReq.flush({});
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(structuredClone(makeSettings()));
        await okImport;
        await settle();
        expect(syncState.isImporting()).toBe(false);

        // Export failure: no POST retry, flags reset, error toast shown.
        syncState.selectedProvider.set(SyncProviderType.Local);
        syncState.localPath.set('/tmp/backup.json');
        const badExport = syncState.exportBackup();
        await settle();
        http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync').flush(
            { error: 'Is a directory', code: 'IO_ERROR' },
            { status: 500, statusText: 'Internal Server Error' },
        );
        await badExport;
        await settle();
        expect(syncState.isExporting()).toBe(false);
        expect(messages(NotificationType.Error)).toContain('Is a directory [IO_ERROR]');
        http.expectNone('/api/settings/sync');

        // Edits made while an export is in flight are persisted right after it finishes.
        const editDuringExport = syncState.exportBackup();
        await settle();
        const heldExport = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/sync');
        const tpl = settingsState.settingsForm.downloads.namingTemplate();
        tpl.value.set('{artist} [{title}]');
        tpl.markAsDirty();
        settingsState.saveSettings();
        await settle();
        http.expectNone('/api/settings');

        heldExport.flush({});
        await editDuringExport;
        await settle();
        const followUpSave = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(followUpSave.request.body.downloads.namingTemplate).toBe('{artist} [{title}]');
        followUpSave.flush({});
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(false);
        http.verify();
    });
});
