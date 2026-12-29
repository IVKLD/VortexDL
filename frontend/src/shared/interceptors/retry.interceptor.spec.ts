import { HttpClient, HttpContext, HttpErrorResponse, provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { BACKGROUND_REQUEST } from './background-request';
import { retryInterceptor } from './retry.interceptor';

describe('retryInterceptor', () => {
    let http: HttpTestingController;
    let client: HttpClient;

    beforeEach(() => {
        vi.useFakeTimers();
        TestBed.configureTestingModule({
            providers: [
                provideHttpClient(withInterceptors([retryInterceptor])),
                provideHttpClientTesting(),
            ],
        });
        http = TestBed.inject(HttpTestingController);
        client = TestBed.inject(HttpClient);
    });

    afterEach(() => {
        try {
            http.verify();
        } finally {
            vi.useRealTimers();
            TestBed.resetTestingModule();
        }
    });

    it('retries GET on 5xx with backoff and eventually succeeds', async () => {
        let result: unknown;
        client.get('/api/settings').subscribe({ next: v => (result = v) });

        http.expectOne('/api/settings').flush('fail', { status: 503, statusText: 'Service Unavailable' });

        await vi.advanceTimersByTimeAsync(999);
        expect(http.match('/api/settings').length).toBe(0);
        await vi.advanceTimersByTimeAsync(1);
        http.expectOne('/api/settings').flush({ ok: true });

        expect(result).toEqual({ ok: true });
    });

    it('never retries mutating requests or non-5xx/network failures', async () => {
        const errors: unknown[] = [];
        client.post('/api/settings', {}).subscribe({ error: e => errors.push(e) });
        client.post('/api/download', {}).subscribe({ error: e => errors.push(e) });
        client.get('/api/settings/sync').subscribe({ error: e => errors.push(e) });

        http.expectOne('/api/settings').flush('boom', { status: 500, statusText: 'Internal Server Error' });
        http.expectOne('/api/download').error(new ProgressEvent('error'), { status: 0, statusText: '' });
        http.expectOne('/api/settings/sync').flush('not found', { status: 404, statusText: 'Not Found' });

        await vi.advanceTimersByTimeAsync(10_000);
        expect(http.match(() => true).length).toBe(0);
        expect(errors.length).toBe(3);
        expect(errors[0]).toBeInstanceOf(HttpErrorResponse);
    });

    it('does not retry background requests', async () => {
        const errors: unknown[] = [];
        client.get('/api/stream/1/probe', {
            context: new HttpContext().set(BACKGROUND_REQUEST, true),
        }).subscribe({ error: e => errors.push(e) });

        http.expectOne('/api/stream/1/probe').flush('boom', { status: 503, statusText: 'Service Unavailable' });

        await vi.advanceTimersByTimeAsync(10_000);
        expect(http.match(() => true).length).toBe(0);
        expect(errors.length).toBe(1);
        expect(errors[0]).toBeInstanceOf(HttpErrorResponse);
    });
});
