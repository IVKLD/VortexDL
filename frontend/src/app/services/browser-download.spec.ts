import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { TestBed } from '@angular/core/testing';
import { MatDialog } from '@angular/material/dialog';
import { MusicTracksService } from '@app/pages/music-tracks-view/music-tracks.service';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { PlayerService } from '@app/services/player.service';
import { AudioFormat, PlayableTrack } from '@shared/models/music-track.model';
import { TrackActionsService } from './track-actions.service';

describe('Browser download actions', () => {
    let clicked: HTMLAnchorElement[];
    let clickSpy: ReturnType<typeof vi.spyOn>;

    beforeEach(() => {
        clicked = [];
        clickSpy = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function (this: HTMLAnchorElement) {
            clicked.push(this);
        });
    });

    afterEach(() => {
        clickSpy.mockRestore();
        TestBed.resetTestingModule();
    });

    it('TrackActionsService.download saves the library track via a browser <a download>', () => {
        TestBed.configureTestingModule({
            providers: [
                { provide: MatDialog, useValue: {} },
                { provide: MusicTracksService, useValue: {} },
                { provide: MusicTracksViewState, useValue: {} },
                { provide: PlayerService, useValue: {} },
            ],
        });
        const actions = TestBed.inject(TrackActionsService);
        const track: PlayableTrack = { id: 7, artist: 'Artist', title: 'Title', format: AudioFormat.MP3 };

        actions.download(track);

        expect(clicked.length).toBe(1);
        expect(clicked[0]!.getAttribute('href')).toBe('/api/stream/7');
        expect(clicked[0]!.getAttribute('download')).toBe('Artist - Title.mp3');
    });

    it('MusicTracksService.downloadDirect saves through the direct endpoint and cleans up the anchor', () => {
        TestBed.configureTestingModule({
            providers: [provideHttpClient(), provideHttpClientTesting()],
        });
        const service = TestBed.inject(MusicTracksService);
        service.downloadDirect('https://soundcloud.com/a/b');

        expect(clicked.length).toBe(1);
        expect(clicked[0]!.getAttribute('href')).toBe(
            `/api/download/direct?url=${encodeURIComponent('https://soundcloud.com/a/b')}`,
        );
        expect(clicked[0]!.hasAttribute('download')).toBe(true);
        expect(clicked[0]!.isConnected).toBe(false);
    });
});
