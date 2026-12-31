import { Observable } from 'rxjs';
import { type Resolution } from '@shared/models/resolution.enum';
import { type SyncOutcomeDto } from './sync-outcome-dto.type';
import { type SyncPlanDto } from './sync-plan-dto.type';

export interface LibrarySyncRunRequest {
    plan: Observable<SyncPlanDto>;
    apply: (resolutions: Record<string, Resolution>) => Observable<SyncOutcomeDto>;
    peerFallback: string;
    localDeviceName?: () => string | undefined;
    successFallback: string;
    conflictFallback: (conflictCount: number) => string;
}
