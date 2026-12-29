import { TestBed } from '@angular/core/testing';
import { Observable, Subject, of } from 'rxjs';
import { SettingsTestingService } from '@app/pages/settings-view/settings.service';
import { NotificationService } from '@app/services/notification.service';
import { ProxyCheckerDialogComponent } from './proxy-checker-dialog.component';

interface ProxyRow {
    url: string;
    loading: boolean;
    valid?: boolean;
    error?: string;
}

interface DialogHarness {
    pastedText: { set: (v: string) => void };
    testAll: () => void;
    copyToClipboard: () => void;
    importStatuses: () => ProxyRow[];
    workingProxies: () => string[];
    isTesting: () => boolean;
    copied: () => boolean;
}

describe('ProxyCheckerDialogComponent', () => {
    let testingServiceMock: { testProxy: ReturnType<typeof vi.fn> };
    let notificationMock: { error: ReturnType<typeof vi.fn>; success: ReturnType<typeof vi.fn>; info: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        testingServiceMock = { testProxy: vi.fn() };
        notificationMock = { error: vi.fn(), success: vi.fn(), info: vi.fn() };

        TestBed.configureTestingModule({
            providers: [
                { provide: SettingsTestingService, useValue: testingServiceMock },
                { provide: NotificationService, useValue: notificationMock },
            ],
        });
        TestBed.overrideComponent(ProxyCheckerDialogComponent, {
            set: { template: '', styles: [] },
        });
    });

    afterEach(() => {
        TestBed.resetTestingModule();
        vi.restoreAllMocks();
    });

    const createHarness = (): DialogHarness => {
        const fixture = TestBed.createComponent(ProxyCheckerDialogComponent);
        return fixture.componentInstance as unknown as DialogHarness;
    };

    it('survives WS verification failure and can run again afterwards', () => {
        const firstRun = new Subject<{ url: string; valid: boolean }>();
        const secondRun = new Subject<{ url: string; valid: boolean }>();
        testingServiceMock.testProxy
            .mockReturnValueOnce(firstRun)
            .mockReturnValueOnce(secondRun);

        const harness = createHarness();
        harness.pastedText.set('socks5://10.0.0.1:1080, socks5://10.0.0.2:1080');

        harness.testAll();
        expect(testingServiceMock.testProxy).toHaveBeenCalledTimes(1);
        expect(harness.isTesting()).toBe(true);
        expect(harness.importStatuses().every(s => s.loading)).toBe(true);

        // Stream dies with premature close before all results arrive.
        firstRun.error(new Error('Connection closed prematurely'));

        expect(harness.isTesting()).toBe(false);
        expect(notificationMock.error).toHaveBeenCalledTimes(1);
        expect(harness.importStatuses().length).toBe(2);
        expect(harness.importStatuses().every(s => !s.loading && s.valid === false)).toBe(true);

        // Second attempt must start a fresh stream (previously the subscription was dead).
        harness.testAll();
        expect(testingServiceMock.testProxy).toHaveBeenCalledTimes(2);
        expect(harness.isTesting()).toBe(true);

        secondRun.next({ url: 'socks5://10.0.0.1:1080', valid: true });
        secondRun.next({ url: 'socks5://10.0.0.2:1080', valid: false });
        secondRun.complete();

        expect(harness.isTesting()).toBe(false);
        expect(harness.workingProxies()).toEqual(['socks5://10.0.0.1:1080']);
    });

    it('handles synchronous throw or error Observable from testProxy without breaking subscription', () => {
        testingServiceMock.testProxy
            .mockImplementationOnce(() => {
                throw new Error('sync failure');
            })
            .mockReturnValueOnce(of({ url: 'http://1.2.3.4:8080', valid: true }));

        const harness = createHarness();
        harness.pastedText.set('http://1.2.3.4:8080');

        harness.testAll();
        expect(harness.isTesting()).toBe(false);
        expect(notificationMock.error).toHaveBeenCalledWith('sync failure');

        harness.testAll();
        expect(testingServiceMock.testProxy).toHaveBeenCalledTimes(2);
        expect(harness.workingProxies()).toEqual(['http://1.2.3.4:8080']);
    });

    it('copyToClipboard works when navigator.clipboard is unavailable (http context)', () => {
        testingServiceMock.testProxy.mockReturnValue(new Observable(sub => {
            sub.next({ url: 'http://1.2.3.4:8080', valid: true });
            sub.complete();
        }));

        const originalDescriptor = Object.getOwnPropertyDescriptor(Navigator.prototype, 'clipboard')
            ?? Object.getOwnPropertyDescriptor(navigator, 'clipboard');
        Object.defineProperty(navigator, 'clipboard', { configurable: true, value: undefined });

        const execCommandMock = vi.fn(() => true);
        const previousExec = (document as Document & { execCommand?: (cmd: string) => boolean }).execCommand;
        (document as Document & { execCommand: (cmd: string) => boolean }).execCommand = execCommandMock;

        try {
            const harness = createHarness();
            harness.pastedText.set('http://1.2.3.4:8080');
            harness.testAll();

            expect(harness.workingProxies()).toEqual(['http://1.2.3.4:8080']);
            expect(() => harness.copyToClipboard()).not.toThrow();
            expect(execCommandMock).toHaveBeenCalledWith('copy');
            expect(harness.copied()).toBe(true);
        } finally {
            if (originalDescriptor) {
                Object.defineProperty(navigator, 'clipboard', originalDescriptor);
            } else {
                delete (navigator as { clipboard?: unknown }).clipboard;
            }
            if (previousExec) {
                (document as Document & { execCommand?: (cmd: string) => boolean }).execCommand = previousExec;
            }
        }
    });
});
