import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { PlayableTrack } from '@shared/models/music-track.model';
import { NotificationService } from './notification.service';
import { AudioEngineService } from './player/audio-engine.service';
import { MediaSessionManagerService } from './player/media-session-manager.service';
import { PlayerStreamProbeService } from './player/stream-probe.service';
import { PlayerService } from './player.service';

class AudioEngineMock {
    public readonly isPlaying = signal(false);
    public readonly progress = signal(0);
    public readonly duration = signal(0);
    public readonly volume = signal(0.2);
    public readonly audio = { currentTime: 0, src: '' };
    public onEnded?: () => void;
    public onError?: (err: MediaError | null) => void;

    public readonly setVolume = vi.fn();
    public readonly toggleMute = vi.fn();
    public readonly seek = vi.fn();
    public readonly stop = vi.fn();
    public readonly playSource = vi.fn().mockResolvedValue(undefined);
}

function createDeferred<T = void>() {
    let resolve!: (value: T) => void;
    let reject!: (reason?: unknown) => void;
    const promise = new Promise<T>((res, rej) => {
        resolve = res;
        reject = rej;
    });
    return { promise, resolve, reject };
}

async function flushPromises(): Promise<void> {
    for (let i = 0; i < 10; i++) {
        await Promise.resolve();
    }
}

const track1: PlayableTrack = {
    id: 1,
    artist: 'Artist',
    title: 'One',
    permalinkUrl: 'https://soundcloud.com/artist/one',
};
const track2: PlayableTrack = {
    id: 2,
    artist: 'Artist',
    title: 'Two',
    permalinkUrl: 'https://soundcloud.com/artist/two',
};

describe('PlayerService playback errors', () => {
    let player: PlayerService;
    let engine: AudioEngineMock;
    let notification: { error: ReturnType<typeof vi.fn>; info: ReturnType<typeof vi.fn>; success: ReturnType<typeof vi.fn> };
    let probe: { probe: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        vi.spyOn(console, 'error').mockImplementation(() => undefined);
        engine = new AudioEngineMock();
        notification = { error: vi.fn(), info: vi.fn(), success: vi.fn() };
        probe = { probe: vi.fn().mockResolvedValue(undefined) };

        TestBed.configureTestingModule({
            providers: [
                { provide: AudioEngineService, useValue: engine },
                {
                    provide: MediaSessionManagerService,
                    useValue: {
                        initHandlers: vi.fn(),
                        updateMetadata: vi.fn(),
                        updatePlaybackState: vi.fn(),
                    },
                },
                { provide: NotificationService, useValue: notification },
                { provide: PlayerStreamProbeService, useValue: probe },
            ],
        });
        player = TestBed.inject(PlayerService);
    });

    afterEach(() => {
        vi.restoreAllMocks();
        TestBed.resetTestingModule();
    });

    it('probes the stream on playback error and shows the backend JSON error with code', async () => {
        const mediaError = { code: 4, message: 'Unsupported source' };
        engine.playSource.mockRejectedValueOnce(mediaError);
        probe.probe.mockRejectedValueOnce(new HttpErrorResponse({
            status: 422,
            statusText: 'Unprocessable Entity',
            error: { error: 'Track is unavailable', code: 'UPSTREAM_ERROR' },
            url: '/api/stream/1/probe',
        }));

        await player.play(track1);
        await flushPromises();

        expect(probe.probe).toHaveBeenCalledTimes(1);
        expect(probe.probe).toHaveBeenCalledWith(track1);
        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(notification.error).toHaveBeenCalledWith('Playback failed: Track is unavailable [UPSTREAM_ERROR]');
        expect(player.currentTrack()).toBeNull();
        expect(player.loadingTrackId()).toBeNull();
        expect(engine.stop).toHaveBeenCalled();
    });

    it('falls back to the original media error when probe succeeds with 204', async () => {
        const mediaError = { code: 4, message: 'bad stream' };
        engine.playSource.mockRejectedValueOnce(mediaError);
        probe.probe.mockResolvedValueOnce(undefined);

        await player.play(track1);
        await flushPromises();

        expect(probe.probe).toHaveBeenCalledTimes(1);
        expect(notification.error).toHaveBeenCalledTimes(1);
        const message = notification.error.mock.calls[0]?.[0] as string;
        expect(message).toContain('Playback failed:');
        expect(message).toContain('MEDIA_ERR_SRC_NOT_SUPPORTED');
    });

    it('falls back to the original media error on a probe network error with status 0', async () => {
        const mediaError = { code: 3, message: 'decode failed' };
        engine.playSource.mockRejectedValueOnce(mediaError);
        probe.probe.mockRejectedValueOnce(new HttpErrorResponse({
            status: 0,
            statusText: 'Unknown Error',
            error: new ProgressEvent('error'),
            url: '/api/stream/1/probe',
        }));

        await player.play(track1);
        await flushPromises();

        expect(notification.error).toHaveBeenCalledTimes(1);
        const message = notification.error.mock.calls[0]?.[0] as string;
        expect(message).toContain('MEDIA_ERR_DECODE');
    });

    it('does not show a notification for a stale probe after switching tracks', async () => {
        const deferred = createDeferred<void>();
        engine.playSource
            .mockRejectedValueOnce({ code: 4, message: 'bad stream' })
            .mockResolvedValueOnce(undefined);
        probe.probe.mockReturnValueOnce(deferred.promise);

        await player.play(track1);
        await flushPromises();

        expect(probe.probe).toHaveBeenCalledTimes(1);
        expect(notification.error).not.toHaveBeenCalled();

        await player.play(track2);
        await flushPromises();

        deferred.resolve();
        await flushPromises();

        expect(notification.error).not.toHaveBeenCalled();
        expect(player.currentTrack()?.id).toBe(2);
    });

    it('deduplicates audio error event and rejected playSource for the same playback', async () => {
        const mediaError = { code: 4, message: 'bad stream' } as MediaError;
        const playDeferred = createDeferred<void>();
        engine.playSource.mockReturnValueOnce(playDeferred.promise);

        await player.play(track1);
        engine.onError?.(mediaError);
        playDeferred.reject(mediaError);
        await flushPromises();

        expect(probe.probe).toHaveBeenCalledTimes(1);
        expect(notification.error).toHaveBeenCalledTimes(1);
    });

    it('does not probe on NotAllowedError (autoplay blocked)', async () => {
        const notAllowedError = { name: 'NotAllowedError', message: 'Autoplay blocked' };
        engine.playSource.mockRejectedValueOnce(notAllowedError);

        await player.play(track1);
        await flushPromises();

        expect(probe.probe).not.toHaveBeenCalled();
        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(notification.error).toHaveBeenCalledWith('Playback failed: Autoplay blocked');
    });

    it('ignores AbortError rejected playSource', async () => {
        engine.playSource.mockRejectedValueOnce({ name: 'AbortError', message: 'aborted' });

        await player.play(track1);
        await flushPromises();

        expect(probe.probe).not.toHaveBeenCalled();
        expect(notification.error).not.toHaveBeenCalled();
    });
});
