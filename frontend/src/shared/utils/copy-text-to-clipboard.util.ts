import { copyTextFallback } from '@shared/utils/copy-text-fallback.util';

export async function copyTextToClipboard(text: string): Promise<boolean> {
    const clipboard = navigator.clipboard;

    if (clipboard && typeof clipboard.writeText === 'function') {
        try {
            await clipboard.writeText(text);
            return true;
        } catch {
            // Fall back to execCommand below.
        }
    }

    return copyTextFallback(text);
}
