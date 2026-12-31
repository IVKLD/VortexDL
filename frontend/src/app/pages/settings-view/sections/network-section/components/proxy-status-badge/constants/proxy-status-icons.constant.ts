import { StatusBadgeVariant } from '@shared/components/status-badge/models/status-badge-variant.enum';

export const PROXY_STATUS_ICONS: Record<StatusBadgeVariant, string> = {
    [StatusBadgeVariant.Checking]: 'sync',
    [StatusBadgeVariant.Success]: 'check_circle',
    [StatusBadgeVariant.Error]: 'error',
    [StatusBadgeVariant.Info]: 'help_outline',
    [StatusBadgeVariant.Idle]: 'help_outline',
};
