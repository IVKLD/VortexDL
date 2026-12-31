import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { expect, vi } from 'vitest';
import { NotificationService } from '@app/services/notification.service';
import { NotificationType } from '@app/services/models/notification-type.enum';
import { apiInterceptor } from '@shared/interceptors/api.interceptor';
import { retryInterceptor } from '@shared/interceptors/retry.interceptor';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { NetworkState } from './sections/network-section/network.state';
import { SyncState } from './sections/sync-section/sync.state';
import { SettingsState } from './settings.state';

export const clone = <T>(v: T): T => structuredClone(v);

export const makeSettings = (patch: Partial<SettingsFormModel> = {}): SettingsFormModel => ({
    soundcloud: { profileUrl: 'https://soundcloud.com/initial-artist', syncInterval: 60, autoSync: true, cachedClientId: 'qa-cid' },
    downloads: { outputPath: '/music', maxConcurrent: 3, namingTemplate: '{artist} - {title}' },
    system: { limitPerPage: 100, maxRetries: 5 },
    network: { useProxy: false, proxyUrl: '', fallbackProxies: [], maxConcurrentProxies: 10 },
    adb: { autoSync: false, devices: [] },
    webdav: { baseUrl: '', remoteDir: 'vortexdl', username: '', password: '' },
    librarySync: {
        enabled: false, autoSync: false, remoteUrl: '', branch: 'main',
        deviceName: '', sshAuthMode: 'system', username: '', password: '',
    },
    ...patch,
});

export const settle = async (turns = 6): Promise<void> => {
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

export const installFakeWebSocket = () => {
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
            send(data: string) { inst.sent.push(data); },
            close() { inst.closed = true; },
            emitOpen() { inst.onopen?.(); },
            emitMessage(data: string) { inst.onmessage?.({ data }); },
            emitClose() { inst.onclose?.(); },
        };
        instances.push(inst);
        return inst;
    };
    vi.stubGlobal('WebSocket', FakeWebSocket);
    return instances;
};

interface SettingsFlowHarness {
    http: HttpTestingController;
    settingsState: SettingsState;
    syncState: SyncState;
    networkState: NetworkState;
    messages(type: NotificationType): string[];
    setMaxConcurrent(value: number): void;
}

export async function initSettingsFlow(body: SettingsFormModel = makeSettings()): Promise<SettingsFlowHarness> {
    TestBed.configureTestingModule({
        providers: [
            provideHttpClient(withInterceptors([retryInterceptor, apiInterceptor])),
            provideHttpClientTesting(),
            SettingsState,
            SyncState,
            NetworkState,
        ],
    });
    const http = TestBed.inject(HttpTestingController);
    const notifications = TestBed.inject(NotificationService);
    const settingsState = TestBed.inject(SettingsState);
    const syncState = TestBed.inject(SyncState);
    const networkState = TestBed.inject(NetworkState);
    expect(settingsState.loaded()).toBe(false);
    await settle(1);
    const req = http.expectOne(r => r.method === 'GET' && r.url === '/api/settings');
    req.flush(clone(body));
    await settle();
    expect(settingsState.loaded()).toBe(true);
    expect(settingsState.saveState()).toBe('saved');
    return {
        http,
        settingsState,
        syncState,
        networkState,
        messages: (type) => notifications.notifications()
            .filter(n => n.type === type)
            .map(n => n.message),
        setMaxConcurrent: (value) => {
            const field = settingsState.settingsForm.downloads.maxConcurrent();
            field.value.set(value);
            field.markAsDirty();
        },
    };
}
