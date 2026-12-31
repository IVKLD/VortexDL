import { required, schema, validate } from '@angular/forms/signals';
import { isValidHttpUrl } from '@shared/utils/is-valid-http-url.util';
import { WebDavSettings } from '@app/pages/settings-view/models/webdav-settings.type';

export const webdavSchema = schema<WebDavSettings>((f) => {
    validate(f.baseUrl, (ctx) => {
        const raw = ctx.value();
        const val = raw.trim();

        if (!val) {
            return raw === '' ? null : { kind: 'whitespace', message: 'Invalid WebDAV URL (e.g. https://webdav.pcloud.com)' };
        }

        return isValidHttpUrl(val)
            ? null
            : { kind: 'pattern', message: 'Invalid WebDAV URL (e.g. https://webdav.pcloud.com)' };
    });
});

export const localPathSchema = schema<string>((f) => {
    required(f, { message: 'Path is required' });
    validate(f, (ctx) => {
        const raw = ctx.value();
        const val = raw.trim();

        if (!val) {
            return raw === '' ? null : { kind: 'whitespace', message: 'Path is required' };
        }

        if (!val.endsWith('.json')) {
            return { kind: 'invalidExtension', message: 'Backup file must have a .json extension' };
        }

        if (val.split('/').some(segment => segment === '..')) {
            return { kind: 'pathTraversal', message: 'Path traversal ("..") is not allowed' };
        }

        return null;
    });
});

export const restoreUrlSchema = schema<string>((f) => {
    required(f, { message: 'URL is required' });
    validate(f, (ctx) => {
        const raw = ctx.value();
        const val = raw.trim();

        if (!val) {
            return raw === '' ? null : { kind: 'whitespace', message: 'URL is required' };
        }

        return isValidHttpUrl(val)
            ? null
            : { kind: 'pattern', message: 'Enter a valid HTTP/HTTPS URL' };
    });
});
