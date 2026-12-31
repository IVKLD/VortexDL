import { Resolution } from '@shared/models/resolution.enum';

export interface SyncApplyRequest {
    resolutions: Record<string, Resolution>;
}
