export function errorName(error: unknown): string | undefined {
    const name = typeof error === 'object' && error !== null ? (error as { name?: unknown }).name : undefined;
    return typeof name === 'string' ? name : undefined;
}
