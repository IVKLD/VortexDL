import { StatusBadgeVariant } from '@shared/components/status-badge/models/status-badge-variant.enum';

export const PROXY_STATUS_LABELS: Record<StatusBadgeVariant, string> = {
    [StatusBadgeVariant.Checking]: 'Checking...',
    [StatusBadgeVariant.Success]: 'Working',
    [StatusBadgeVariant.Error]: 'Failed',
    [StatusBadgeVariant.Info]: 'Untested',
    [StatusBadgeVariant.Idle]: 'Untested',
};
