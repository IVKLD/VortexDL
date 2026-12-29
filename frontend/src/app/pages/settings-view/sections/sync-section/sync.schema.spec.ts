import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { form } from '@angular/forms/signals';
import { WebDavSettings } from '../../models/settings-form.model';
import { localPathSchema, restoreUrlSchema, webdavSchema } from './sync.schema';

describe('sync schemas', () => {
    const checkWebdav = (baseUrl: string): boolean => {
        const model = signal<WebDavSettings>({ baseUrl, remoteDir: 'vortexdl', username: 'user', password: 'pass' });
        return TestBed.runInInjectionContext(() => form(model, webdavSchema))().valid();
    };
    const checkLocalPath = (val: string): boolean =>
        TestBed.runInInjectionContext(() => form(signal(val), localPathSchema))().valid();
    const checkRestoreUrl = (val: string): boolean =>
        TestBed.runInInjectionContext(() => form(signal(val), restoreUrlSchema))().valid();

    it('WebDAV URL may be empty but must be a valid http/https URL once filled', () => {
        expect(checkWebdav('')).toBe(true);
        expect(checkWebdav('https://webdav.pcloud.com')).toBe(true);
        for (const bad of ['https:// ', '   ', 'ftp://webdav.example.com', 'not-a-url']) {
            expect(checkWebdav(bad), bad).toBe(false);
        }
    });

    it('local snapshot path requires lowercase .json and forbids traversal segments', () => {
        expect(checkLocalPath('/tmp/vortexdl.json')).toBe(true);
        expect(checkLocalPath('./backup/vortexdl.json')).toBe(true);
        for (const bad of ['   ', 'not-a-backup.txt', '/tmp/backup.JSON', '../escape.json', '/tmp/../escape.json']) {
            expect(checkLocalPath(bad), bad).toBe(false);
        }
    });

    it('Direct URL requires a non-empty http/https URL', () => {
        expect(checkRestoreUrl('https://example.com/state.json')).toBe(true);
        for (const bad of ['', '   ', 'not-a-url', 'ftp://example.com/a.json', 'file:///tmp/a.json']) {
            expect(checkRestoreUrl(bad), bad).toBe(false);
        }
    });
});
