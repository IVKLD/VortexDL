import {Component, inject} from '@angular/core';
import {NotificationService} from '@app/services/notifications/notification.service';
import {MatIcon} from '@angular/material/icon';
import { NotificationType } from '@shared/models/notification-type.enum';
import { NOTIFICATION_ICONS } from './constants/notification-icons.constant';

@Component({
    selector: 'app-sidebar-notifications',
    imports: [MatIcon],
    templateUrl: './sidebar-notifications.html',
    styleUrl: './sidebar-notifications.scss',
})
export class SidebarNotifications {
    protected readonly service = inject(NotificationService);
    protected readonly NotificationType = NotificationType;

    protected iconFor(type: NotificationType): string {
        return NOTIFICATION_ICONS[type];
    }
}
