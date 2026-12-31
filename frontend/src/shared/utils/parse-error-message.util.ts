import { HttpErrorResponse } from '@angular/common/http';
import { formatMediaError, isKnownMediaErrorCode } from '@shared/utils/format-media-error.util';

/**
 * Strips long query parameters (e.g. AWS signed tokens, CloudFront parameters) from URLs inside error strings.
 */
const sanitizeUrls = (message: string): string =>
    message.replace(/https?:\/\/[^\s)"'`]+(?:\?[^\s)"'`]+)?/g, (url) => {
        try {
            const parsed = new URL(url);

            if (parsed.search && parsed.search.length > 20) {
                return `${parsed.origin}${parsed.pathname}`;
            }

            return url;
        } catch {
            const queryIdx = url.indexOf('?');
            return queryIdx !== -1 ? url.substring(0, queryIdx) : url;
        }
    });

/**
 * Cleans technical Rust/HTTP error boilerplate into human-readable messages.
 */
const cleanTechnicalBoilerplate = (message: string): string => {
    let clean = message;

    // HTTP status server/client error (403 Forbidden) for url (...) -> 403 Forbidden
    clean = clean.replace(/HTTP status (?:server|client) error \((\d{3}\s+[^)]+)\)(?:\s+for url\s*\([^)]*\))?/gi, '$1');

    // reqwest::Error { kind: ..., ... } -> Network error ($1)
    clean = clean.replace(/reqwest::Error\s*\{\s*kind:\s*([^,}]+)[^}]*\}/gi, 'Network error ($1)');

    // "Download failed: Download failed: ..." deduplication
    clean = clean.replace(/^(?:Download failed:\s*)+/gi, 'Download failed: ');

    // Anyhow / stack trace prefixes
    clean = clean.replace(/\n\s*caused by:\s*/gi, ' → ');

    return clean.trim();
};

const isMediaError = (error: unknown): error is MediaError =>
    typeof error === 'object'
    && error !== null
    && 'code' in error
    && typeof (error as { code: unknown }).code === 'number'
    && isKnownMediaErrorCode((error as { code: number }).code)
    && !(error instanceof HttpErrorResponse);

const parseHttpErrorObject = (errObj: unknown): string => {
    if (!errObj || typeof errObj !== 'object') {
        return '';
    }

    const message = ('error' in errObj && typeof errObj.error === 'string' ? errObj.error : undefined)
        || ('message' in errObj && typeof errObj.message === 'string' ? errObj.message : undefined);
    const code = 'code' in errObj && typeof errObj.code === 'string' ? errObj.code : undefined;

    if (message && code) {
        return `${message} [${code}]`;
    }

    if (message) {
        return message;
    }

    return code ?? '';
};

const parseHttpError = (error: HttpErrorResponse, fallback: string): string => {
    const errObj = error.error;

    if (typeof errObj === 'string' && errObj.trim().length > 0) {
        return errObj;
    }

    const fromObject = parseHttpErrorObject(errObj);

    if (fromObject) {
        return fromObject;
    }

    if (error.message) {
        return error.message;
    }

    if (error.status) {
        return `HTTP ${error.status} ${error.statusText}`;
    }

    return fallback;
};

const parseObjectError = (error: object): string => {
    if ('message' in error && typeof (error as { message: unknown }).message === 'string') {
        return (error as { message: string }).message;
    }

    if ('error' in error && typeof (error as { error: unknown }).error === 'string') {
        return (error as { error: string }).error;
    }

    return String(error);
};

const extractRawErrorMessage = (error: unknown, fallback: string): string => {
    if (typeof error === 'string') {
        return error;
    }

    if (isMediaError(error)) {
        return formatMediaError(error);
    }

    if (error instanceof HttpErrorResponse) {
        return parseHttpError(error, fallback);
    }

    if (error instanceof Error) {
        return error.name && error.name !== 'Error'
            ? `${error.message || fallback} [${error.name}]`
            : error.message;
    }

    if (typeof error === 'object' && error !== null) {
        return parseObjectError(error);
    }

    return String(error);
};

export const parseErrorMessage = (error: unknown, fallback = 'Operation failed'): string => {
    if (!error) {
        return fallback;
    }

    const rawMessage = extractRawErrorMessage(error, fallback);

    if (!rawMessage || rawMessage === '[object Object]') {
        return fallback;
    }

    const sanitized = sanitizeUrls(rawMessage);
    return cleanTechnicalBoilerplate(sanitized) || fallback;
};
