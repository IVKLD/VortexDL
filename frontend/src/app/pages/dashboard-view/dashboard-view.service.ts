import { HttpClient } from '@angular/common/http';
import { inject, Injectable } from '@angular/core';
import { Observable } from 'rxjs';
import { LibraryStats } from '@app/pages/dashboard-view/models/library-stats.type';
import { NotificationService } from '@app/services/notifications/notification.service';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';

@Injectable({ providedIn: 'root' })
export class DashboardViewService {
    private readonly _http = inject(HttpClient);
    private readonly _notification = inject(NotificationService);

    public getStats(): Observable<LibraryStats> {
        return this._http.get<LibraryStats>('/downloads/stats').pipe(
            withNotification(this._notification, null, 'Failed to load dashboard statistics')
        );
    }

    public clearDeletedHistory(): Observable<void> {
        return this._http.delete<void>('/downloads/stats').pipe(
            withNotification(
                this._notification,
                'Deleted tracks history cleared',
                'Failed to clear deleted tracks history'
            )
        );
    }
}
