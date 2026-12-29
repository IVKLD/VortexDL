import { TestBed } from '@angular/core/testing';
import { AppNotification, NotificationService } from './notification.service';

describe('NotificationService', () => {
    let service: NotificationService;

    const firstNotification = (): AppNotification => {
        const [notification] = service.notifications();
        if (!notification) {
            throw new Error('Expected at least one notification');
        }
        return notification;
    };

    beforeEach(() => {
        vi.useFakeTimers();
        TestBed.configureTestingModule({});
        service = TestBed.inject(NotificationService);
    });

    afterEach(() => {
        vi.useRealTimers();
        TestBed.resetTestingModule();
    });

    it('dismisses non-error notifications on activate', () => {
        service.info('Saved');
        const id = firstNotification().id;

        service.activate(id);

        expect(firstNotification().dismissing).toBe(true);
        vi.advanceTimersByTime(300);
        expect(service.notifications()).toHaveLength(0);
    });

    it('expands an error without dismissing and pauses the auto-dismiss timer while expanded', () => {
        service.error('git clone failed: permission denied', 4000);
        const id = firstNotification().id;

        vi.advanceTimersByTime(1000);
        service.activate(id);

        expect(firstNotification().expanded).toBe(true);
        expect(firstNotification().dismissing).toBeUndefined();

        // Auto-dismiss must not fire while expanded.
        vi.advanceTimersByTime(10_000);
        expect(service.notifications()).toHaveLength(1);
        expect(firstNotification().dismissing).toBeUndefined();

        // Collapsing restarts a fresh timeout.
        service.activate(id);
        expect(firstNotification().expanded).toBe(false);

        vi.advanceTimersByTime(3999);
        expect(firstNotification().dismissing).toBeUndefined();
        vi.advanceTimersByTime(1);
        expect(firstNotification().dismissing).toBe(true);
        vi.advanceTimersByTime(300);
        expect(service.notifications()).toHaveLength(0);
    });

    it('allows explicit dismissal of an expanded error', () => {
        service.error('ssh: connection refused');
        const id = firstNotification().id;

        service.activate(id);
        expect(firstNotification().expanded).toBe(true);

        service.dismiss(id);
        expect(firstNotification().dismissing).toBe(true);

        vi.advanceTimersByTime(300);
        expect(service.notifications()).toHaveLength(0);
    });

    it('keeps an expanded error expanded and untimed when the same error repeats', () => {
        service.error('git fetch failed', 4000);
        const id = firstNotification().id;
        service.activate(id);

        service.error('git fetch failed', 4000);

        expect(firstNotification().expanded).toBe(true);
        vi.advanceTimersByTime(10_000);
        expect(firstNotification().dismissing).toBeUndefined();
    });

    it('does not expand non-error notifications when activated', () => {
        service.success('Done');
        const id = firstNotification().id;

        service.activate(id);

        expect(firstNotification().expanded).toBeUndefined();
        expect(firstNotification().dismissing).toBe(true);
    });
});
