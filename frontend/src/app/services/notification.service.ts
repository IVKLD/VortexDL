import {Injectable, signal} from '@angular/core';

export enum NotificationType {
    Info = 'info',
    Success = 'success',
    Error = 'error'
}

export interface AppNotification {
    id: string;
    message: string;
    type: NotificationType;
    dismissing?: boolean;
    shaking?: boolean;
    expanded?: boolean;
}

@Injectable({
    providedIn: 'root'
})
export class NotificationService {
    private readonly _notifications = signal<AppNotification[]>([]);
    private readonly _timeouts = new Map<string, ReturnType<typeof setTimeout>>();
    private readonly _durations = new Map<string, number>();
    private readonly MAX_NOTIFICATIONS = 5;

    public readonly notifications = this._notifications.asReadonly();

    private show(message: string, type: NotificationType, duration = 4000) {
        // De-duplication: If same active notification exists, refresh its timeout and trigger shake
        const existing = this._notifications().find(
            n => n.message === message && n.type === type && !n.dismissing
        );

        if (existing) {
            this.clearDismissTimeout(existing.id);

            // Trigger shake
            this._notifications.update(prev =>
                prev.map(n => n.id === existing.id ? { ...n, shaking: true } : n)
            );

            // Stop shake animation after 500ms
            setTimeout(() => {
                this._notifications.update(prev =>
                    prev.map(n => n.id === existing.id ? { ...n, shaking: false } : n)
                );
            }, 500);

            if (duration > 0) {
                this._durations.set(existing.id, duration);
                if (!existing.expanded) {
                    this.scheduleDismiss(existing.id, duration);
                }
            }
            return;
        }

        // Limit concurrent notifications
        const activeNotifications = this._notifications().filter(n => !n.dismissing);
        if (activeNotifications.length >= this.MAX_NOTIFICATIONS) {
            const oldest = activeNotifications[0];
            if (oldest) {
                this.dismiss(oldest.id);
            }
        }

        const id = Math.random().toString(36).substring(2, 9);
        const notification: AppNotification = {id, message, type};

        this._notifications.update(prev => [...prev, notification]);

        if (duration > 0) {
            this._durations.set(id, duration);
            this.scheduleDismiss(id, duration);
        }
    }

    private scheduleDismiss(id: string, duration: number) {
        this.clearDismissTimeout(id);
        const timeout = setTimeout(() => {
            this.dismiss(id);
        }, duration);
        this._timeouts.set(id, timeout);
    }

    private clearDismissTimeout(id: string) {
        const timeout = this._timeouts.get(id);
        if (timeout) {
            clearTimeout(timeout);
            this._timeouts.delete(id);
        }
    }

    public info(message: string, duration = 4000) {
        this.show(message, NotificationType.Info, duration);
    }

    public success(message: string, duration = 4000) {
        this.show(message, NotificationType.Success, duration);
    }

    public error(message: string, duration = 4000) {
        this.show(message, NotificationType.Error, duration);
    }

    /** Errors expand/collapse in place; other notifications are dismissed. */
    public activate(id: string) {
        const target = this._notifications().find(n => n.id === id);
        if (!target || target.dismissing) {
            return;
        }
        if (target.type !== NotificationType.Error) {
            this.dismiss(id);
            return;
        }

        const expanded = !target.expanded;
        this._notifications.update(prev =>
            prev.map(n => n.id === id ? { ...n, expanded } : n)
        );
        if (expanded) {
            this.clearDismissTimeout(id);
        } else {
            const duration = this._durations.get(id);
            if (duration && duration > 0) {
                this.scheduleDismiss(id, duration);
            }
        }
    }

    public dismiss(id: string) {
        this.clearDismissTimeout(id);
        this._durations.delete(id);

        this._notifications.update(prev =>
            prev.map(n => n.id === id ? { ...n, dismissing: true } : n)
        );

        setTimeout(() => {
            this._notifications.update(prev => prev.filter(n => n.id !== id));
        }, 300);
    }
}
