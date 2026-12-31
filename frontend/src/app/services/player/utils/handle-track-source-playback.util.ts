export function handleTrackSourcePlayback(
    promise: Promise<void>,
    isCurrent: () => boolean,
    onLoadingEnd: () => void,
    onError: (error: unknown) => void,
): void {
    promise
        .then(() => {
            if (isCurrent()) onLoadingEnd();
        })
        .catch((error) => {
            if (!isCurrent()) return;
            onLoadingEnd();
            onError(error);
        });
}
