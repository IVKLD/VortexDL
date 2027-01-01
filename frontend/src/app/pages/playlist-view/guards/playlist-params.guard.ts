import { inject } from '@angular/core';
import { type CanActivateFn, Router } from '@angular/router';
import { SupportedPlatform } from '@shared/models/supported-platform.enum';
import { playlistUrlFromInput } from '@app/pages/search-view/utils/playlist-url-from-input.util';
import { isSupportedPlatform } from '@app/pages/playlist-view/utils/is-supported-platform.util';

const isValidId = (platform: string | null, id: string | null): boolean => {
    if (!id || !isSupportedPlatform(platform)) return false;
    if (platform === SupportedPlatform.YouTube) return /^[A-Za-z0-9_-]+$/.test(id);
    return /^[A-Za-z0-9:_-]+$/.test(id);
};

export const playlistParamsGuard: CanActivateFn = (route) => {
    const router = inject(Router);
    const params = route.queryParamMap;
    const url = params.get('url');

    if (url && playlistUrlFromInput(url)) return true;
    if (isValidId(params.get('platform'), params.get('id'))) return true;

    return router.createUrlTree(['/search']);
};
