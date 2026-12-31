import { HttpInterceptorFn } from '@angular/common/http';
import { inject } from '@angular/core';
import { LoadingService } from '@shared/services/loading.service';
import { finalize } from 'rxjs';
import { BACKGROUND_REQUEST } from './background-request';

export const loadingInterceptor: HttpInterceptorFn = (req, next) => {
    if (req.context.get(BACKGROUND_REQUEST)) {
        return next(req);
    }

    const loadingService = inject(LoadingService);
    loadingService.start();
    return next(req).pipe(finalize(() => loadingService.stop()));
};
