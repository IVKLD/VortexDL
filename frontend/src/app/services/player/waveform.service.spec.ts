import { provideHttpClient, withInterceptors } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { apiInterceptor } from '@shared/interceptors/api.interceptor';
import { PlayerWaveformService } from './waveform.service';

describe('PlayerWaveformService', () => {
    let service: PlayerWaveformService;
    let http: HttpTestingController;

    beforeEach(() => {
        TestBed.configureTestingModule({
            providers: [
                provideHttpClient(withInterceptors([apiInterceptor])),
                provideHttpClientTesting(),
            ],
        });
        service = TestBed.inject(PlayerWaveformService);
        http = TestBed.inject(HttpTestingController);
    });

    afterEach(() => {
        http.verify();
        TestBed.resetTestingModule();
    });

    it('loads waveform samples and caches non-empty responses', () => {
        let first: number[] | undefined;
        service.get(42).subscribe((samples) => (first = samples));

        const req = http.expectOne('/api/stream/42/waveform');
        expect(req.request.method).toBe('GET');
        req.flush({ samples: [0.1, 0.9] });
        expect(first).toEqual([0.1, 0.9]);

        let second: number[] | undefined;
        service.get(42).subscribe((samples) => (second = samples));
        http.expectNone('/api/stream/42/waveform');
        expect(second).toEqual([0.1, 0.9]);
    });
});
