import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { apiInterceptor } from '@shared/interceptors/api.interceptor';
import { retryInterceptor } from '@shared/interceptors/retry.interceptor';
import { SettingsState } from '../../settings.state';
import { installFakeWebSocket, makeSettings, settle } from '../../settings.flow.harness';
import { AdbSectionComponent } from './adb-section.component';

describe('AdbSectionComponent', () => {
    afterEach(() => {
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('adds auto-discovered devices only after server settings are loaded', async () => {
        const sockets = installFakeWebSocket();

        TestBed.configureTestingModule({
            providers: [
                provideHttpClient(withInterceptors([retryInterceptor, apiInterceptor])),
                provideHttpClientTesting(),
                SettingsState,
            ],
        });
        TestBed.overrideComponent(AdbSectionComponent, { set: { template: '' } });

        const http = TestBed.inject(HttpTestingController);
        const settingsState = TestBed.inject(SettingsState);
        await settle(1);
        const settingsReq = http.expectOne(r => r.method === 'GET' && r.url === '/api/settings');

        const fixture = TestBed.createComponent(AdbSectionComponent);
        fixture.componentRef.setInput('form', settingsState.settingsForm.adb);
        fixture.detectChanges();
        await settle(1);

        http.expectOne(r => r.method === 'GET' && r.url === '/api/devices').flush(['device-1']);
        await settle();
        fixture.detectChanges();
        await settle();

        expect(settingsState.settingsForm.adb.devices().value()).toEqual([]);
        expect(settingsState.settingsForm().dirty()).toBe(false);
        expect(settingsState.saveState()).toBe('idle');

        settingsReq.flush(structuredClone(makeSettings({ adb: { autoSync: true, devices: [] } })));
        await settle();
        fixture.detectChanges();
        await settle();
        fixture.detectChanges();
        await settle();

        expect(settingsState.settingsForm.adb.autoSync().value()).toBe(true);
        expect(settingsState.settingsForm.adb.devices().value()).toEqual([
            { deviceId: 'device-1', remoteMusicDir: '', enabled: false },
        ]);
        expect(settingsState.settingsForm().dirty()).toBe(true);

        sockets[0]!.emitMessage(JSON.stringify(['device-1', 'device-2']));
        await settle();
        fixture.detectChanges();
        await settle();
        fixture.detectChanges();
        await settle();

        expect(settingsState.settingsForm.adb.devices().value().map(d => d.deviceId))
            .toEqual(['device-1', 'device-2']);

        settingsState.saveSettings();
        await settle();
        const saveReq = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(saveReq.request.body.adb).toEqual({
            autoSync: true,
            devices: [
                { deviceId: 'device-1', remoteMusicDir: '', enabled: false },
                { deviceId: 'device-2', remoteMusicDir: '', enabled: false },
            ],
        });
        saveReq.flush({});
        await settle();
        expect(settingsState.settingsForm().dirty()).toBe(false);

        settingsState.settingsForm.adb.devices().value.set([]);
        settingsState.settingsForm.adb.devices().markAsDirty();
        await settle();
        fixture.detectChanges();
        await settle();
        fixture.detectChanges();
        await settle();

        expect(settingsState.settingsForm.adb.devices().value()).toEqual([]);
        http.verify();
    });
});
