import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { DialogRef } from '@angular/cdk/dialog';
import { of, throwError } from 'rxjs';
import { MusicTracksService } from '@app/pages/music-tracks-view/music-tracks.service';
import { DownloadHistoryService } from '@app/services/download-history.service';
import { NotificationService } from '@app/services/notification.service';
import { DownloadDialogComponent } from './download-dialog.component';

interface DialogHarness {
    urlField: () => { value: () => string; invalid: () => boolean; reset: (v?: string) => void };
    isDownloading: () => boolean;
    onDownload: () => void;
    onDownloadDirect: () => void;
}

describe('DownloadDialogComponent', () => {
    let trackServiceMock: { download: ReturnType<typeof vi.fn>; downloadDirect: ReturnType<typeof vi.fn> };
    let historyMock: { history: ReturnType<typeof signal<string[]>>; add: ReturnType<typeof vi.fn>; remove: ReturnType<typeof vi.fn> };
    let notificationMock: { error: ReturnType<typeof vi.fn>; success: ReturnType<typeof vi.fn>; info: ReturnType<typeof vi.fn> };
    let dialogRefMock: { close: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        trackServiceMock = { download: vi.fn(), downloadDirect: vi.fn() };
        historyMock = { history: signal<string[]>([]), add: vi.fn(), remove: vi.fn() };
        notificationMock = { error: vi.fn(), success: vi.fn(), info: vi.fn() };
        dialogRefMock = { close: vi.fn() };

        TestBed.configureTestingModule({
            providers: [
                { provide: MusicTracksService, useValue: trackServiceMock },
                { provide: DownloadHistoryService, useValue: historyMock },
                { provide: NotificationService, useValue: notificationMock },
                { provide: DialogRef, useValue: dialogRefMock },
            ],
        });
        TestBed.overrideComponent(DownloadDialogComponent, {
            set: { template: '', styles: [] },
        });
    });

    afterEach(() => {
        TestBed.resetTestingModule();
    });

    const createHarness = (): DialogHarness => {
        const fixture = TestBed.createComponent(DownloadDialogComponent);
        return fixture.componentInstance as unknown as DialogHarness;
    };

    it('on 409 conflict shows error toast, keeps dialog open and does NOT pollute history', () => {
        trackServiceMock.download.mockReturnValue(
            throwError(() => new HttpErrorResponse({
                status: 409,
                statusText: 'Conflict',
                error: { error: 'URL is already being processed', code: 'ALREADY_PROCESSING' },
            })),
        );

        const h = createHarness();
        h.urlField().reset('  https://soundcloud.com/artist/track  ');
        h.onDownload();

        expect(trackServiceMock.download).toHaveBeenCalledWith('https://soundcloud.com/artist/track');
        expect(notificationMock.error).toHaveBeenCalledTimes(1);
        expect(notificationMock.error.mock.calls[0]?.[0]).toContain('URL is already being processed');
        expect(historyMock.add).not.toHaveBeenCalled();
        expect(dialogRefMock.close).not.toHaveBeenCalled();
        expect(h.isDownloading()).toBe(false);
    });

    it('closes dialog and records history only after a successful download; invalid URLs are blocked', () => {
        trackServiceMock.download.mockReturnValue(of(undefined));

        const h = createHarness();
        h.urlField().reset('https://example.com/not-a-track');
        h.onDownload();
        h.onDownloadDirect();
        expect(trackServiceMock.download).not.toHaveBeenCalled();
        expect(trackServiceMock.downloadDirect).not.toHaveBeenCalled();

        h.urlField().reset('  https://soundcloud.com/artist/track  ');
        h.onDownload();
        expect(historyMock.add).toHaveBeenCalledWith('https://soundcloud.com/artist/track');
        expect(dialogRefMock.close).toHaveBeenCalledTimes(1);
        expect(h.isDownloading()).toBe(false);
    });

    it('Download to browser uses the trimmed URL and the direct download path', () => {
        const h = createHarness();
        h.urlField().reset('  https://youtu.be/dQw4w9WgXcQ  ');
        h.onDownloadDirect();

        expect(trackServiceMock.downloadDirect).toHaveBeenCalledWith('https://youtu.be/dQw4w9WgXcQ');
        expect(historyMock.add).toHaveBeenCalledWith('https://youtu.be/dQw4w9WgXcQ');
        expect(dialogRefMock.close).toHaveBeenCalledTimes(1);
        expect(trackServiceMock.download).not.toHaveBeenCalled();
    });
});
