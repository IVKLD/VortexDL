import { pattern, required, schema } from '@angular/forms/signals';
import { WebDavPayload } from '@app/pages/settings-view/models/webdav-payload.type';

export const webdavSchema = schema<WebDavPayload>((f) => pattern(f.baseUrl, /^\s*https?:\/\/[^/\s?#]+(?:[/?#]\S*)?\s*$/i, { message: 'Invalid WebDAV URL (e.g. https://webdav.pcloud.com)' }));

export const localPathSchema = schema<string>((f) => {
    required(f, { message: 'Path is required' });
    pattern(f, /\S/, { message: 'Path is required' });
    pattern(f, /\.json$/, { message: 'Backup file must have a .json extension' });
    pattern(f, /^(?!.*(?:^|\/)\.\.(?:\/|$))/, { message: 'Path traversal ("..") is not allowed' });
});

export const restoreUrlSchema = schema<string>((f) => {
    required(f, { message: 'URL is required' });
    pattern(f, /^\s*https?:\/\/[^/\s?#]+(?:[/?#]\S*)?\s*$/i, { message: 'Enter a valid HTTP/HTTPS URL' });
});
