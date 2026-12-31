import { provideHttpClient } from '@angular/common/http';
import { HttpTestingController, provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { BACKGROUND_REQUEST } from '@shared/interceptors/background-request';
import { PlayerWaveformApiService } from './waveform-api.service';
import { WaveformRdo } from './models/waveform-rdo.type';

describe('PlayerWaveformApiService', () => {
    let service: PlayerWaveformApiService;
    let httpMock: HttpTestingController;

    beforeEach(() => {
        TestBed.configureTestingModule({
            providers: [provideHttpClient(), provideHttpClientTesting()],
        });
        service = TestBed.inject(PlayerWaveformApiService);
        httpMock = TestBed.inject(HttpTestingController);
    });

    afterEach(() => {
        httpMock.verify();
        TestBed.resetTestingModule();
    });

    it('requests waveform with background context', () => {
        let response: WaveformRdo | undefined;

        service.get(7).subscribe((result) => (response = result));

        const request = httpMock.expectOne('/stream/7/waveform');
        expect(request.request.method).toBe('GET');
        expect(request.request.context.get(BACKGROUND_REQUEST)).toBe(true);

        request.flush({ samples: [0.2, 0.8] });
        expect(response).toEqual({ samples: [0.2, 0.8] });
    });
});
