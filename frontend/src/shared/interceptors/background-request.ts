import { HttpContextToken } from '@angular/common/http';

/**
 * Marks requests that should not trigger the global loading indicator
 * and should not be retried (e.g. background stream probes).
 */
export const BACKGROUND_REQUEST = new HttpContextToken<boolean>(() => false);
