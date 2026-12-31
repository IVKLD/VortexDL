import { Resolution } from '@app/services/models/resolution.enum';

export interface SyncApplyRequest {
    resolutions: Record<string, Resolution>;
}
