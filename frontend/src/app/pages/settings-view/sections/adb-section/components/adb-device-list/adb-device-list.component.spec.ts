import { Component, signal } from '@angular/core';
import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { apiInterceptor } from '@shared/interceptors/api.interceptor';
import { retryInterceptor } from '@shared/interceptors/retry.interceptor';
import { TestBed } from '@angular/core/testing';
import { form, FormRoot, FieldTree } from '@angular/forms/signals';
import { of } from 'rxjs';
import { SettingsState } from '@app/pages/settings-view/settings.state';
import { SettingsService } from '@app/pages/settings-view/settings.service';
import { NotificationService } from '@app/services/notification.service';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { LibrarySyncService } from '@app/services/library-sync.service';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { AdbDeviceSettings } from '@app/pages/settings-view/models/settings-form.model';
import { AdbDeviceListComponent } from './adb-device-list.component';

@Component({
    imports: [AdbDeviceListComponent, FormRoot],
    template: `
        <form [formRoot]="form">
            <app-adb-device-list [form]="form" [connectedDevices]="connected()" />
        </form>
    `,
})
class HostComponent {
    public readonly form: FieldTree<AdbDeviceSettings[]> = TestBed.runInInjectionContext(() =>
        form(
            signal<AdbDeviceSettings[]>([
                { deviceId: 'emulator-5554', remoteMusicDir: '/sdcard/Music', enabled: false },
            ]),
        ),
    );
    public readonly connected = signal<string[]>(['emulator-5554']);
}

describe('AdbDeviceListComponent', () => {
    let saveSettings: ReturnType<typeof vi.fn>;

    beforeEach(() => {
        saveSettings = vi.fn();
        TestBed.configureTestingModule({
            imports: [HostComponent],
            providers: [
                { provide: SettingsState, useValue: { saveSettings } },
                { provide: SettingsService, useValue: { getDeviceStorages: () => of([]) } },
                { provide: NotificationService, useValue: { error: vi.fn(), success: vi.fn(), info: vi.fn() } },
                { provide: DownloadTrackingService, useValue: { getOperation: () => undefined } },
                {
                    provide: LibrarySyncService,
                    useValue: { planDeviceSync: vi.fn(), applyDeviceSync: vi.fn(), resolveConflicts: vi.fn() },
                },
                { provide: MusicTracksViewState, useValue: { refresh: () => of([]) } },
            ],
        });
    });

    afterEach(() => {
        TestBed.resetTestingModule();
    });

    it('toggles enabled through the actual slide toggle button and saves', async () => {
        const fixture = TestBed.createComponent(HostComponent);
        fixture.detectChanges();
        await fixture.whenStable();

        const host = fixture.componentInstance;
        const button = fixture.nativeElement.querySelector(
            'mat-slide-toggle button[role="switch"]',
        ) as HTMLButtonElement;
        expect(button).toBeTruthy();
        expect(button.getAttribute('aria-checked')).toBe('false');

        button.click();
        fixture.detectChanges();
        await fixture.whenStable();

        expect(button.getAttribute('aria-checked')).toBe('true');
        expect(host.form().value()[0]?.enabled).toBe(true);
        expect(saveSettings).toHaveBeenCalledTimes(1);
    });

    it('toggles after the device array is replaced with an auto-discovered device', async () => {
        const fixture = TestBed.createComponent(HostComponent);
        const host = fixture.componentInstance;
        host.form().value.set([]);
        fixture.detectChanges();
        await fixture.whenStable();

        host.form().value.set([
            { deviceId: 'emulator-5554', remoteMusicDir: '', enabled: false },
        ]);
        fixture.detectChanges();
        await fixture.whenStable();

        const button = fixture.nativeElement.querySelector(
            'mat-slide-toggle button[role="switch"]',
        ) as HTMLButtonElement;
        expect(button).toBeTruthy();
        expect(button.getAttribute('aria-checked')).toBe('false');

        button.click();
        fixture.detectChanges();
        await fixture.whenStable();

        expect(button.getAttribute('aria-checked')).toBe('true');
        expect(host.form().value()[0]?.enabled).toBe(true);
        expect(saveSettings).toHaveBeenCalledTimes(1);
    });

    it('toggles the second device after syncDevicesWithConfig appends a device', async () => {
        const fixture = TestBed.createComponent(HostComponent);
        const host = fixture.componentInstance;
        fixture.detectChanges();
        await fixture.whenStable();

        // Mimic syncDevicesWithConfig appending a connected device while preserving existing references.
        const current = [...host.form().value()];
        current.push({ deviceId: 'emulator-5556', remoteMusicDir: '', enabled: false });
        host.form().value.set(current);
        fixture.detectChanges();
        await fixture.whenStable();

        const buttons = fixture.nativeElement.querySelectorAll(
            'mat-slide-toggle button[role="switch"]',
        ) as NodeListOf<HTMLButtonElement>;
        expect(buttons.length).toBe(2);
        buttons[1]!.click();
        fixture.detectChanges();
        await fixture.whenStable();

        expect(buttons[1]!.getAttribute('aria-checked')).toBe('true');
        expect(host.form().value()[1]?.enabled).toBe(true);
        expect(saveSettings).toHaveBeenCalledTimes(1);
    });
});

describe('AdbDeviceListComponent with SettingsState persistence', () => {
    const settle = async (turns = 6): Promise<void> => {
        for (let i = 0; i < turns; i++) {
            await new Promise<void>(resolve => setTimeout(resolve, 0));
        }
    };

    @Component({
        imports: [AdbDeviceListComponent, FormRoot],
        template: `
            <form [formRoot]="state.settingsForm">
                <app-adb-device-list
                    [form]="state.settingsForm.adb.devices"
                    [connectedDevices]="['emulator-5554']"
                />
            </form>
        `,
    })
    class RealHostComponent {
        public readonly state = TestBed.inject(SettingsState);
    }

    const makeSettings = () => ({
        soundcloud: { profileUrl: '', syncInterval: 60, autoSync: true, cachedClientId: null },
        downloads: { outputPath: './downloads', maxConcurrent: 3, namingTemplate: '{artist} - {title}' },
        system: { limitPerPage: 100, maxRetries: 5 },
        network: { useProxy: false, proxyUrl: '', fallbackProxies: [], maxConcurrentProxies: 10 },
        adb: {
            autoSync: false,
            devices: [{ deviceId: 'emulator-5554', remoteMusicDir: '/sdcard/Music', enabled: false }],
        },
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
    });

    let http: HttpTestingController;

    beforeEach(() => {
        TestBed.configureTestingModule({
            imports: [RealHostComponent],
            providers: [
                provideHttpClient(withInterceptors([retryInterceptor, apiInterceptor])),
                provideHttpClientTesting(),
                SettingsState,
                { provide: DownloadTrackingService, useValue: { getOperation: () => undefined } },
                {
                    provide: LibrarySyncService,
                    useValue: {
                        planDeviceSync: vi.fn(),
                        applyDeviceSync: vi.fn(),
                        resolveConflicts: vi.fn(),
                    },
                },
                { provide: MusicTracksViewState, useValue: { refresh: () => of([]) } },
            ],
        });
        http = TestBed.inject(HttpTestingController);
    });

    afterEach(() => {
        http.verify();
        TestBed.resetTestingModule();
    });

    it('persists toggles across repeated clicks and save resets', async () => {
        const fixture = TestBed.createComponent(RealHostComponent);
        fixture.detectChanges();
        await settle();
        http.expectOne(r => r.method === 'GET' && r.url === '/api/settings').flush(makeSettings());
        await settle();
        fixture.detectChanges();
        await fixture.whenStable();

        const host = fixture.componentInstance;
        const getButton = () =>
            fixture.nativeElement.querySelector(
                'mat-slide-toggle button[role="switch"]',
            ) as HTMLButtonElement;

        expect(getButton().getAttribute('aria-checked')).toBe('false');

        getButton().click();
        fixture.detectChanges();
        await settle();
        expect(getButton().getAttribute('aria-checked')).toBe('true');
        expect(host.state.settingsForm.adb.devices().value()[0]?.enabled).toBe(true);

        http.expectOne(
            r => r.method === 'GET' && r.url === '/api/devices/emulator-5554/storage',
        ).flush([]);
        await settle();

        const firstSave = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(firstSave.request.body.adb.devices[0].enabled).toBe(true);
        firstSave.flush({});
        await settle();
        fixture.detectChanges();
        expect(getButton().getAttribute('aria-checked')).toBe('true');

        getButton().click();
        fixture.detectChanges();
        await settle();
        expect(getButton().getAttribute('aria-checked')).toBe('false');
        expect(host.state.settingsForm.adb.devices().value()[0]?.enabled).toBe(false);

        const secondSave = http.expectOne(r => r.method === 'POST' && r.url === '/api/settings');
        expect(secondSave.request.body.adb.devices[0].enabled).toBe(false);
        secondSave.flush({});
        await settle();
        fixture.detectChanges();
        expect(getButton().getAttribute('aria-checked')).toBe('false');
    });
});
