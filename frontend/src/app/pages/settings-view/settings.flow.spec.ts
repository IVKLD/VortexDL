import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { form, required } from '@angular/forms/signals';
import { firstValueFrom } from 'rxjs';
import { NotificationService, NotificationType } from '@app/services/notification.service';
import { apiInterceptor } from '@shared/interceptors/api.interceptor';
import { retryInterceptor } from '@shared/interceptors/retry.interceptor';
import { SettingsFormModel } from './models/settings-form.model';
import { SyncProviderType } from './models/sync.model';
import { NetworkState } from './sections/network-section/network.state';
import { SyncState } from './sections/sync-section/sync.state';
import { SettingsTestingService } from './settings.service';
import { SettingsState } from './settings.state';

const clone = <T>(v: T): T => structuredClone(v);

const makeSettings = (patch: Partial<SettingsFormModel> = {}): SettingsFormModel => ({
    soundcloud: {
        profileUrl: 'https://soundcloud.com/initial-artist',
        syncInterval: 60,
        autoSync: true,
        cachedClientId: 'qa-cid',
    },
    downloads: { outputPath: '/music', maxConcurrent: 3, namingTemplate: '{artist} - {title}' },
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
        sshAuthMode: 'system',
        username: '',
        password: '',
    },
    ...patch,
});

const settle = async (turns = 6): Promise<void> => {
    for (let i = 0; i < turns; i++) {
        await new Promise<void>(resolve => setTimeout(resolve, 0));
    }
};

interface FakeWs {
    url: string;
    onopen: (() => void) | null;
    onmessage: ((e: { data: string }) => void) | null;
    onclose: (() => void) | null;
    onerror: ((e: unknown) => void) | null;
    sent: string[];
    closed: boolean;
    send: (data: string) => void;
    close: () => void;
    emitOpen: () => void;
    emitMessage: (data: string) => void;
    emitClose: () => void;
}

const installFakeWebSocket = (): FakeWs[] => {
    const instances: FakeWs[] = [];
    const FakeWebSocket = function (this: unknown, url: string): FakeWs {
        const inst: FakeWs = {
            url,
            onopen: null,
            onmessage: null,
            onclose: null,
            onerror: null,
            sent: [],
            closed: false,
            send(data: string) {
                inst.sent.push(data);
            },
            close() {
                inst.closed = true;
            },
            emitOpen() {
                inst.onopen?.();
            },
            emitMessage(data: string) {
                inst.onmessage?.({ data });
            },
            emitClose() {
                inst.onclose?.();
            },
        };
        instances.push(inst);
        return inst;
    };
    vi.stubGlobal('WebSocket', FakeWebSocket);
    return instances;
};

describe('Settings flow (state <-> HTTP <-> API contract)', () => {
    let http: HttpTestingController;
    let notifications: NotificationService;
    let settingsState: SettingsState;
    let syncState: SyncState;
    let networkState: NetworkState;

    const messages = (type: NotificationType): string[] =>
        notifications
            .notifications()
            .filter(n => n.type === type)
            .map(n => n.message);

    const setMaxConcurrent = (value: number): void => {
        const field = settingsState.settingsForm.downloads.maxConcurrent();
        field.value.set(value);
        field.markAsDirty();
    };

    const flushInitialLoad = async (body = makeSettings()): Promise<void> => {
        expect(settingsState.loaded()).toBe(false);
        await settle(1);
        const req = http.expectOne(r => r.method === 'GET' && r.url === '/api/settings');
        req.flush(clone(body));
        await settle();
        expect(settingsState.loaded()).toBe(true);
        expect(settingsState.saveState()).toBe('saved');
    };

    const init = async (): Promise<void> => {
        TestBed.configureTestingModule({
            providers: [
                provideHttpClient(withInterceptors([retryInterceptor, apiInterceptor])),
                provideHttpClientTesting(),
                SettingsState,
                SyncState,
                NetworkState,
            ],
        });
        http = TestBed.inject(HttpTestingController);
        notifications = TestBed.inject(NotificationService);
        settingsState = TestBed.inject(SettingsState);
        syncState = TestBed.inject(SyncState);
        networkState = TestBed.inject(NetworkState);
        await flushInitialLoad();
    };

    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('persists control-driven toggles and validates conditionally required fields', async () => {
        await init();

        const autoSync = settingsState.settingsForm.adb.autoSync();
        autoSync.controlValue.set(true);
        expect(autoSync.value()).toBe(true);
        settingsState.saveSettings();
        await settle();
        const toggleReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(toggleReq.request.body.adb.autoSync).toBe(true);
        toggleReq.flush({});
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(false);

        const librarySync = settingsState.settingsForm.librarySync;
        librarySync.enabled().controlValue.set(true);
        expect(librarySync.remoteUrl().invalid()).toBe(true);
        expect(settingsState.settingsForm().valid()).toBe(false);
        settingsState.saveSettings();
        await settle();
        http.expectNone(r => r.method === 'POST' && r.url === '/api/settings');

        librarySync.remoteUrl().controlValue.set('ssh://forgejo@host/vortexdl-library.git');
        expect(settingsState.settingsForm().valid()).toBe(true);
        settingsState.saveSettings();
        await settle();
        const libraryReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(libraryReq.request.body.librarySync).toEqual({
            enabled: true,
            autoSync: false,
            remoteUrl: 'ssh://forgejo@host/vortexdl-library.git',
            branch: 'main',
            deviceName: '',
            sshAuthMode: 'system',
            username: '',
            password: '',
        });
        libraryReq.flush({});
        await settle();
        http.verify();
    });

    it('serializes overlapping saves, rejects invalid saves, and retries failed saves', async () => {
        await init();
        expect(settingsState.settingsForm().dirty()).toBe(false);
        expect(settingsState.saveState()).toBe('saved');
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(3);

        // Edit #1 starts a POST with the full camelCase settings contract.
        setMaxConcurrent(10);
        expect(settingsState.saveState()).toBe('dirty');
        settingsState.saveSettings();
        await settle();
        expect(settingsState.saveState()).toBe('saving');
        const first = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(first.request.body).toEqual({
            ...makeSettings(),
            downloads: { ...makeSettings().downloads, maxConcurrent: 10 },
        });

        // Edit #2 while the first POST is in flight must wait, not race it.
        setMaxConcurrent(20);
        settingsState.saveSettings();
        await settle();
        http.expectNone(r => r.method === 'POST' && r.url === '/api/settings');

        first.flush({});
        await settle();
        const second = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(second.request.body.downloads.maxConcurrent).toBe(20);
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(20);

        // Edit during the second POST is persisted by a third POST after it completes.
        setMaxConcurrent(30);
        settingsState.saveSettings();
        await settle();
        http.expectNone('/api/settings');
        second.flush({});
        await settle();
        const third = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(third.request.body.downloads.maxConcurrent).toBe(30);
        third.flush({});
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(false);
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(30);

        // Invalid form: no HTTP request, user is told why.
        setMaxConcurrent(0);
        settingsState.saveSettings();
        await settle();
        http.expectNone('/api/settings');
        expect(messages(NotificationType.Error)).toContain(
            'Settings not saved: please fix the highlighted invalid fields',
        );

        // Failed POST is not retried (POST is non-idempotent), stays dirty and recovers on next trigger.
        setMaxConcurrent(12);
        settingsState.saveSettings();
        await settle();
        http.expectOne('/api/settings').flush(
            { error: 'disk is full' },
            { status: 500, statusText: 'Internal Server Error' },
        );
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(true);
        expect(settingsState.saveState()).toBe('error');
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(12);
        expect(messages(NotificationType.Error)).toContain('disk is full');

        settingsState.saveSettings();
        await settle();
        http.expectOne('/api/settings').flush({});
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(false);
        expect(settingsState.saveState()).toBe('saved');
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(12);
        http.verify();
    });

    it('reloads settings on demand while preserving unsaved edits unless forced', async () => {
        await init();
        setMaxConcurrent(55);

        const softReload = settingsState.loadSettings();
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(
            clone({ ...makeSettings(), downloads: { ...makeSettings().downloads, maxConcurrent: 99 } }),
        );
        await softReload;
        await settle();
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(55);

        const forcedReload = settingsState.loadSettings(true);
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(
            clone({ ...makeSettings(), downloads: { ...makeSettings().downloads, maxConcurrent: 77 } }),
        );
        await forcedReload;
        await settle();
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(77);
        expect(settingsState.settingsForm().dirty()).toBe(false);
        http.verify();
    });

    it('import drains pending saves, suspends autosave during the operation, and never writes imported state back', async () => {
        await init();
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
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(clone(imported));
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
        await init();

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
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(clone(makeSettings()));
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

    it('diagnostics: SoundCloud test contract, proxy websocket contract, and retry after failure', async () => {
        const wsInstances = installFakeWebSocket();
        await init();
        const testing = TestBed.inject(SettingsTestingService);

        const scOk = firstValueFrom(testing.testSoundCloud('https://soundcloud.com/artist'));
        await settle();
        const scReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings/test/soundcloud');
        expect(scReq.request.body).toEqual({ url: 'https://soundcloud.com/artist' });
        scReq.flush('ok');
        await scOk;
        await settle();
        expect(messages(NotificationType.Success)).toContain('SoundCloud URL is valid');

        const scBad = firstValueFrom(testing.testSoundCloud('https://example.com/artist')).catch(err => err);
        await settle();
        http.expectOne('/api/settings/test/soundcloud').flush(
            { error: 'Invalid SoundCloud profile', code: 'BAD_REQUEST' },
            { status: 400, statusText: 'Bad Request' },
        );
        await scBad;
        await settle();
        expect(messages(NotificationType.Error)).toContain('Invalid SoundCloud profile [BAD_REQUEST]');

        const proxyField = TestBed.runInInjectionContext(() =>
            form(signal('  socks5://127.0.0.1:1080  '), f => required(f)),
        );

        networkState.testProxy(proxyField);
        expect(networkState.isTesting()).toBe(true);
        expect(wsInstances.length).toBe(1);
        expect(wsInstances[0]!.url).toBe(`ws://${window.location.host}/api/settings/test/proxy/ws`);
        wsInstances[0]!.emitOpen();
        expect(wsInstances[0]!.sent).toEqual([JSON.stringify(['socks5://127.0.0.1:1080'])]);
        wsInstances[0]!.emitMessage(JSON.stringify({ url: 'socks5://127.0.0.1:1080', valid: true }));
        await settle();
        expect(networkState.isTesting()).toBe(false);
        expect(messages(NotificationType.Success)).toContain('Proxy connection successful');

        // Premature WS close resets the tester instead of leaving it stuck.
        networkState.testProxy(proxyField);
        expect(networkState.isTesting()).toBe(true);
        expect(wsInstances.length).toBe(2);
        wsInstances[1]!.emitOpen();
        wsInstances[1]!.emitClose();
        await settle();
        expect(networkState.isTesting()).toBe(false);
        expect(networkState.canTest(proxyField)).toBe(true);
        expect(messages(NotificationType.Error)).toContain('Connection closed prematurely');

        // Retrying after the failure opens a fresh WS and succeeds.
        networkState.testProxy(proxyField);
        expect(wsInstances.length).toBe(3);
        wsInstances[2]!.emitOpen();
        wsInstances[2]!.emitMessage(JSON.stringify({ url: 'socks5://127.0.0.1:1080', valid: true }));
        await settle();
        expect(networkState.isTesting()).toBe(false);
        http.verify();
    });
});
