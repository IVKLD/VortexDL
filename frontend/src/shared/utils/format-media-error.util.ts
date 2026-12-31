const MEDIA_ERROR_CODES: Record<number, { code: string; description: string }> = {
    1: { code: 'MEDIA_ERR_ABORTED', description: 'Playback was aborted' },
    2: { code: 'MEDIA_ERR_NETWORK', description: 'Network error while loading audio' },
    3: { code: 'MEDIA_ERR_DECODE', description: 'Audio decoding failed (corrupted or incompatible stream)' },
    4: { code: 'MEDIA_ERR_SRC_NOT_SUPPORTED', description: 'Audio source unavailable or format not supported' },
};

export const isKnownMediaErrorCode = (code: number): boolean => code in MEDIA_ERROR_CODES;

export const formatMediaError = (error: MediaError | null): string => {
    if (!error) {
        return 'Unknown media error [MEDIA_ERR_UNKNOWN]';
    }

    const info = MEDIA_ERROR_CODES[error.code];

    if (!info) {
        return error.message
            ? `${error.message} [MEDIA_ERR_${error.code}]`
            : `Unknown media error [MEDIA_ERR_${error.code}]`;
    }

    const detail = error.message?.trim();
    return detail
        ? `${info.description}: ${detail} [${info.code}]`
        : `${info.description} [${info.code}]`;
};
