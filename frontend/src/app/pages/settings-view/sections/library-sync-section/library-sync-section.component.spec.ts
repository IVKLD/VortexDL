import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { apply, form } from '@angular/forms/signals';
import { type LibrarySyncStatus } from '@app/services/models/library-sync-status.type';
import { type LibrarySyncSettings } from '@app/pages/settings-view/models/library-sync-settings.type';
import { LibrarySyncSectionComponent } from './library-sync-section.component';
import { LibrarySyncState } from './library-sync.state';
import { librarySyncSchema } from './library-sync.schema';

const defaultSettings = (): LibrarySyncSettings => ({
    enabled: false,
    autoSync: false,
    remoteUrl: '',
    branch: 'main',
    deviceName: '',
    sshAuthMode: 'system',
    username: '',
    password: '',
});

const fullStatus = (): LibrarySyncStatus => ({
    deviceId: 'device-1',
    deviceName: 'Test device',
    clock: {},
    localTracks: 3,
    invalidTracks: 0,
    git: {
        enabled: true,
        remoteUrl: 'https://example.com/library.git',
        branch: 'main',
        repoInitialized: true,
        lfsAvailable: true,
    },
    peers: [],
});

describe('LibrarySyncSectionComponent', () => {
    const status = signal<LibrarySyncStatus | null>(null);
    const isLoadingStatus = signal(false);
    const statusError = signal<string | null>(null);
    const testResult = signal(null);
    const isTesting = signal(false);
    const isSyncing = signal(false);
    const keyInfo = signal(null);
    const isGeneratingKey = signal(false);

    const stateMock = {
        status,
        isLoadingStatus,
        statusError,
        testResult,
        isTesting,
        isSyncing,
        keyInfo,
        isGeneratingKey,
        refreshStatus: vi.fn(),
        testConnection: vi.fn(),
        syncViaGit: vi.fn(),
        copyPublicKey: vi.fn(),
        generateSshKey: vi.fn(),
    };

    const createFixture = () => {
        TestBed.configureTestingModule({});
        TestBed.overrideComponent(LibrarySyncSectionComponent, {
            set: { providers: [{ provide: LibrarySyncState, useValue: stateMock }] },
        });
        const libraryForm = TestBed.runInInjectionContext(() =>
            form(signal(defaultSettings()), (field) => apply(field, librarySyncSchema))
        );
        const fixture = TestBed.createComponent(LibrarySyncSectionComponent);
        fixture.componentRef.setInput('form', libraryForm);
        return fixture;
    };

    afterEach(() => {
        status.set(null);
        isLoadingStatus.set(false);
        statusError.set(null);
        TestBed.resetTestingModule();
    });

    it('renders partial status without git or peers data', () => {
        status.set({
            deviceId: 'device-1',
            deviceName: 'Test device',
            clock: {},
            localTracks: 0,
            invalidTracks: 0,
        } as unknown as LibrarySyncStatus);

        const fixture = createFixture();
        fixture.detectChanges();

        const text = fixture.nativeElement.textContent as string;
        expect(text).toContain('Not initialized');
        expect(text).toContain('Not configured');
        expect(text).toContain('No peers known yet.');
    });

    it('shows loading placeholder while status is null and renders loaded status', () => {
        isLoadingStatus.set(true);

        const fixture = createFixture();
        fixture.detectChanges();
        expect(fixture.nativeElement.textContent).toContain('Loading sync status');

        isLoadingStatus.set(false);
        status.set(fullStatus());
        fixture.detectChanges();

        const text = fixture.nativeElement.textContent as string;
        expect(text).toContain('Test device');
        expect(text).toContain('Initialized');
        expect(text).toContain('https://example.com/library.git');
    });
});
