import { HttpClient, HttpContext, provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { LoadingService } from '@app/services/loading.service';
import { BACKGROUND_REQUEST } from './background-request';
import { loadingInterceptor } from './loading.interceptor';

describe('loadingInterceptor', () => {
    let http: HttpTestingController;
    let client: HttpClient;
    let loading: { start: ReturnType<typeof vi.fn>; stop: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        loading = { start: vi.fn(), stop: vi.fn() };
        TestBed.configureTestingModule({
            providers: [
                provideHttpClient(withInterceptors([loadingInterceptor])),
                provideHttpClientTesting(),
                { provide: LoadingService, useValue: loading },
            ],
        });
        http = TestBed.inject(HttpTestingController);
        client = TestBed.inject(HttpClient);
    });

    afterEach(() => {
        http.verify();
        TestBed.resetTestingModule();
    });

    it('tracks loading for normal requests', () => {
        client.get('/api/settings').subscribe();

        expect(loading.start).toHaveBeenCalledTimes(1);
        expect(loading.stop).not.toHaveBeenCalled();

        http.expectOne('/api/settings').flush({ ok: true });
        expect(loading.stop).toHaveBeenCalledTimes(1);
    });

    it('skips global loading for background requests', () => {
        client.get('/api/stream/1/probe', {
            context: new HttpContext().set(BACKGROUND_REQUEST, true),
        }).subscribe();

        expect(loading.start).not.toHaveBeenCalled();
        http.expectOne('/api/stream/1/probe').flush(null, { status: 204, statusText: 'No Content' });
        expect(loading.stop).not.toHaveBeenCalled();
    });
});
