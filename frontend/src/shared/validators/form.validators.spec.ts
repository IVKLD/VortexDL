import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { form, required } from '@angular/forms/signals';
import {
    downloadUrl,
    isSoundCloudOrYouTubeUrl,
    isSoundCloudUrl,
    isYouTubeUrl,
    parseHttpUrl,
    soundCloudUrl,
    youTubeUrl,
} from './form.validators';

describe('form.validators', () => {
    it('accepts real SoundCloud/YouTube links and rejects host spoofing and non-http schemes', () => {
        expect(isSoundCloudUrl('https://soundcloud.com/artist/likes?si=abc123XYZ')).toBe(true);
        expect(isSoundCloudUrl('https://on.soundcloud.com/AbCdEf123')).toBe(true);
        expect(isSoundCloudUrl('https://soundcloud.com/')).toBe(false);
        expect(isSoundCloudUrl('https://soundcloud.com.evil.example/artist')).toBe(false);

        expect(isYouTubeUrl('https://youtu.be/dQw4w9WgXcQ')).toBe(true);
        expect(isYouTubeUrl('https://notyoutube.com/watch?v=1')).toBe(false);

        expect(parseHttpUrl('ftp://example.com/a')).toBeNull();
        expect(isSoundCloudOrYouTubeUrl('https://example.com/a')).toBe(false);
    });

    it('keeps required errors separate from format errors in signal forms', () => {
        TestBed.runInInjectionContext(() => {
            const scModel = signal('');
            const scForm = form(scModel, f => {
                required(f);
                soundCloudUrl(f);
            });
            expect(scForm().errors().map(e => e.kind)).toEqual(['required']);
            scModel.set('https://soundcloud.com.evil.example/a');
            expect(scForm().errors()[0]?.kind).toBe('soundcloudUrl');
            scModel.set('https://soundcloud.com/artist?si=abc');
            expect(scForm().valid()).toBe(true);

            const ytModel = signal('https://youtu.be/abc123');
            const ytForm = form(ytModel, f => youTubeUrl(f));
            expect(ytForm().valid()).toBe(true);

            const dlModel = signal('https://example.com/a/b');
            const dlForm = form(dlModel, f => downloadUrl(f));
            expect(dlForm().invalid()).toBe(true);
        });
    });
});
