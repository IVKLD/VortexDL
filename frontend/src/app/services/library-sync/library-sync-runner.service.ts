import { inject, Injectable } from '@angular/core';
import { firstValueFrom } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { LibrarySyncService } from '@app/services/library-sync/library-sync.service';
import { LibrarySyncDialogsService } from '@app/pages/settings-view/sections/library-sync-section/library-sync-dialogs.service';
import { type LibrarySyncRunRequest } from '@app/services/library-sync/models/library-sync-run-request.type';
import { Resolution } from '@shared/models/resolution.enum';
import { type SyncOutcomeDto } from '@app/services/library-sync/models/sync-outcome-dto.type';
import { SyncOutcomeStatus } from '@app/services/library-sync/models/sync-outcome-status.enum';

@Injectable({ providedIn: 'root' })
export class LibrarySyncRunnerService {
    private readonly _api = inject(LibrarySyncService);
    private readonly _dialogs = inject(LibrarySyncDialogsService);
    private readonly _notification = inject(NotificationService);

    private notifyOutcome(outcome: SyncOutcomeDto, request: LibrarySyncRunRequest) {
        if (outcome.status === SyncOutcomeStatus.Applied) {
            this._notification.success(outcome.message || request.successFallback);
            return;
        }

        this._notification.error(
            outcome.message || request.conflictFallback(outcome.conflicts.length)
        );
    }

    public async run(request: LibrarySyncRunRequest): Promise<SyncOutcomeDto | null> {
        const plan = await firstValueFrom(request.plan);
        let resolutions: Record<string, Resolution> = {};

        if (plan.conflicts.length > 0) {
            const chosen = await this._dialogs.resolveConflicts(
                plan.conflicts,
                plan.peerName || request.peerFallback,
                request.localDeviceName?.()
            );

            if (!chosen) {
                return null;
            }

            resolutions = chosen;
        }

        const outcome = await firstValueFrom(request.apply(resolutions));
        this.notifyOutcome(outcome, request);
        return outcome;
    }
}
