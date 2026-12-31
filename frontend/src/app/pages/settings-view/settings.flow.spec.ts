import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { form, required } from '@angular/forms/signals';
import { firstValueFrom } from 'rxjs';
import { NotificationType } from '@app/services/models/notification-type.enum';
import { SettingsTestingService } from './settings.service';
import {
    initSettingsFlow, installFakeWebSocket, makeSettings, settle,
} from './settings.flow.harness';

describe('Settings flow (state <-> HTTP <-> API contract)', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('persists control-driven toggles and validates conditionally required fields', async () => {
        const { http, settingsState } = await initSettingsFlow();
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
        const { http, settingsState, messages, setMaxConcurrent } = await initSettingsFlow();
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
        const { http, settingsState, setMaxConcurrent } = await initSettingsFlow();
        setMaxConcurrent(55);

        const softReload = settingsState.loadSettings();
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(
            structuredClone({ ...makeSettings(), downloads: { ...makeSettings().downloads, maxConcurrent: 99 } }),
        );
        await softReload;
        await settle();
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(55);

        const forcedReload = settingsState.loadSettings(true);
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(
            structuredClone({ ...makeSettings(), downloads: { ...makeSettings().downloads, maxConcurrent: 77 } }),
        );
        await forcedReload;
        await settle();
        expect(settingsState.settingsForm.downloads.maxConcurrent().value()).toBe(77);
        expect(settingsState.settingsForm().dirty()).toBe(false);
        http.verify();
    });

    it('diagnostics: SoundCloud test contract, proxy websocket contract, and retry after failure', async () => {
        const wsInstances = installFakeWebSocket();
        const { http, networkState, messages } = await initSettingsFlow();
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
