import { NotificationType } from '@app/services/models/notification-type.enum';

export interface AppNotification {
    id: string;
    message: string;
    type: NotificationType;
    dismissing?: boolean;
    shaking?: boolean;
    expanded?: boolean;
}
