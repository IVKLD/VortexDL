import { HttpErrorResponse } from '@angular/common/http';

const DRM_CODE = 'DRM_PROTECTED';

const errorCode = (value: unknown): string | undefined => {
    if (!value || typeof value !== 'object') {
        return undefined;
    }

    const record = value as { code?: unknown; error?: unknown };

    if (typeof record.code === 'string') {
        return record.code;
    }

    return errorCode(record.error);
};

const containsDrmCode = (value: unknown): boolean => {
    if (typeof value === 'string') {
        return value.includes(DRM_CODE);
    }

    if (!value || typeof value !== 'object') {
        return false;
    }

    const record = value as { code?: unknown; error?: unknown; message?: unknown };

    if (record.code === DRM_CODE) {
        return true;
    }

    if (containsDrmCode(record.error)) {
        return true;
    }

    return typeof record.message === 'string' && record.message.includes(DRM_CODE);
};

const errorStatus = (error: unknown): number | undefined => {
    if (error instanceof HttpErrorResponse) {
        return error.status;
    }

    if (!error || typeof error !== 'object') {
        return undefined;
    }

    const status = (error as { status?: unknown }).status;
    return typeof status === 'number' ? status : undefined;
};

export function isDrmProtectionError(error: unknown): boolean {
    if (containsDrmCode(error)) {
        return true;
    }

    if (errorStatus(error) !== 422) {
        return false;
    }

    const body = error instanceof HttpErrorResponse
        ? error.error
        : (error as { error?: unknown }).error;
    const code = errorCode(body);
    return code === undefined || code === DRM_CODE;
}
