export interface DownloadOptions {
    successMessage?: string;
    errorMessage?: string;
    pendingTrackId?: number;
    onSuccess?: () => void;
    onSettled?: () => void;
}
