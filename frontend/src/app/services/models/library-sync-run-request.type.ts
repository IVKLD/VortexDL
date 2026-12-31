import { Observable } from 'rxjs';
import { type Resolution } from '@app/services/models/resolution.enum';
import { type SyncOutcomeDto } from '@app/services/models/sync-outcome-dto.type';
import { type SyncPlanDto } from '@app/services/models/sync-plan-dto.type';

export interface LibrarySyncRunRequest {
    plan: Observable<SyncPlanDto>;
    apply: (resolutions: Record<string, Resolution>) => Observable<SyncOutcomeDto>;
    peerFallback: string;
    localDeviceName?: () => string | undefined;
    successFallback: string;
    conflictFallback: (conflictCount: number) => string;
}
