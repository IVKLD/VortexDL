import { MonoTypeOperatorFunction, catchError, pipe, tap, throwError } from 'rxjs';
import { NotificationService } from '@app/services/notifications/notification.service';
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';

export const withNotification = <T>(
    notification: NotificationService,
    successMsg?: string | (() => string) | null,
    errorFallback: string | (() => string) = 'Operation failed'
): MonoTypeOperatorFunction<T> => pipe(
        tap(() => {
            if (successMsg) {
                const msg = typeof successMsg === 'function' ? successMsg() : successMsg;

                if (msg) {
                    notification.success(msg);
                }
            }
        }),
        catchError((error: unknown) => {
            const fallback = typeof errorFallback === 'function' ? errorFallback() : errorFallback;
            notification.error(parseErrorMessage(error, fallback));
            return throwError(() => error);
        })
    );
