import { TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { BACKGROUND_REQUEST } from '@shared/interceptors/background-request';
import { PlayerWaveformService } from './waveform.service';

describe('PlayerWaveformService', () => {
    let service: PlayerWaveformService;
    let httpMock: HttpTestingController;

    beforeEach(() => {
        TestBed.configureTestingModule({
            providers: [provideHttpClient(), provideHttpClientTesting()],
        });
        service = TestBed.inject(PlayerWaveformService);
        httpMock = TestBed.inject(HttpTestingController);
    });

    afterEach(() => {
        httpMock.verify();
        TestBed.resetTestingModule();
    });

    it('marks waveform requests as background', () => {
        let samples: number[] = [];

        service.get(7).subscribe((result) => (samples = result));

        const request = httpMock.expectOne('/stream/7/waveform');
        expect(request.request.context.get(BACKGROUND_REQUEST)).toBe(true);

        request.flush({ samples: [0.2, 0.8] });
        expect(samples).toEqual([0.2, 0.8]);
    });

    it('serves subsequent calls from cache without new request', () => {
        const results: number[][] = [];

        service.get(7).subscribe((result) => results.push(result));

        const request = httpMock.expectOne('/stream/7/waveform');
        request.flush({ samples: [0.2, 0.8] });

        service.get(7).subscribe((result) => results.push(result));
        httpMock.expectNone('/stream/7/waveform');

        expect(results).toEqual([
            [0.2, 0.8],
            [0.2, 0.8],
        ]);
    });

    it('does not cache empty samples', () => {
        service.get(7).subscribe();

        httpMock.expectOne('/stream/7/waveform').flush({ samples: [] });

        service.get(7).subscribe();
        httpMock.expectOne('/stream/7/waveform').flush({ samples: [0.5] });
    });
});
