import {HttpInterceptorFn} from '@angular/common/http';
import {retry, timer} from 'rxjs';
import {BACKGROUND_REQUEST} from './background-request';

const IDEMPOTENT_METHODS = new Set(['GET', 'HEAD', 'OPTIONS']);

export const retryInterceptor: HttpInterceptorFn = (req, next) => {
    if (!IDEMPOTENT_METHODS.has(req.method) || req.context.get(BACKGROUND_REQUEST)) {
        return next(req);
    }

    return next(req).pipe(
        retry({
            count: 2,
            delay: (error, retryCount) => {
                if (error.status >= 500 || error.status === 0) {
                    const delayMs = retryCount * 1000;
                    console.warn(`HTTP ${error.status} on ${req.url}. Retrying attempt ${retryCount} in ${delayMs}ms...`);
                    return timer(delayMs);
                }

                throw error;
            }
        })
    );
};
