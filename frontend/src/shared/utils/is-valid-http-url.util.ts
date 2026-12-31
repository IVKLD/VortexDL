import { parseHttpUrl } from '@shared/utils/parse-http-url.util';

export const isValidHttpUrl = (value: string): boolean => parseHttpUrl(value) !== null;
