import { NotificationType } from '@app/services/models/notification-type.enum';

export const NOTIFICATION_ICONS: Record<NotificationType, string> = {
    [NotificationType.Info]: 'info',
    [NotificationType.Success]: 'check_circle',
    [NotificationType.Error]: 'error',
};
