export const splitProxyLines = (text: string): string[] =>
    text.split(/[\n,;]+/).map(l => l.trim()).filter(l => l.length > 0);
