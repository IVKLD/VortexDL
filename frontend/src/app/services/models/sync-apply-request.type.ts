import { Resolution } from '@app/services/models/resolution.type';

export interface SyncApplyRequest {
    resolutions: Record<string, Resolution>;
}
