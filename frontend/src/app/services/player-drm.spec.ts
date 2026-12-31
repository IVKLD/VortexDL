import { HttpErrorResponse } from '@angular/common/http';
import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { NotificationService } from './notification.service';
import { AudioEngineService } from './player/audio-engine.service';
import { PlayerStreamProbeService } from './player/stream-probe.service';
import { PlayerService } from './player.service';
import { TrackRestrictionService } from './track-restriction.service';

class AudioEngineMock {
    public readonly isPlaying = signal(false);
    public readonly progress = signal(0);
    public readonly duration = signal(0);
    public readonly volume = signal(0.2);
    public readonly audio = { currentTime: 0, src: '', duration: Number.NaN };
    public onEnded?: () => void;
    public onError?: (err: MediaError | null) => void;

    public readonly setVolume = vi.fn();
    public readonly toggleMute = vi.fn();
    public readonly seek = vi.fn();
    public readonly stop = vi.fn();
    public readonly playSource = vi.fn().mockResolvedValue(undefined);
}

const playlist = {
    id: 'playlist-1',
    permalinkUrl: 'https://soundcloud.com/artist/sets/mix',
};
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
const track3: PlayableTrack = {
    id: 3,
    artist: 'Artist',
    title: 'Three',
    permalinkUrl: 'https://soundcloud.com/artist/three',
};
const mediaError = { code: 4, message: 'Source not supported' } as MediaError;

function drmError(): HttpErrorResponse {
    return new HttpErrorResponse({
        status: 422,
        statusText: 'Unprocessable Entity',
        error: { error: 'Track is DRM-protected and cannot be played', code: 'DRM_PROTECTED' },
        url: '/api/stream/1/probe',
    });
}

async function flushPromises(): Promise<void> {
    for (let i = 0; i < 30; i++) {
        await Promise.resolve();
    }
}

describe('PlayerService DRM handling', () => {
    let player: PlayerService;
    let engine: AudioEngineMock;
    let notification: {
        error: ReturnType<typeof vi.fn>;
        info: ReturnType<typeof vi.fn>;
        success: ReturnType<typeof vi.fn>;
    };
    let probe: { probe: ReturnType<typeof vi.fn> };

    beforeEach(() => {
        vi.spyOn(console, 'error').mockImplementation(() => undefined);
        localStorage.clear();
        engine = new AudioEngineMock();
        notification = { error: vi.fn(), info: vi.fn(), success: vi.fn() };
        probe = { probe: vi.fn().mockResolvedValue(undefined) };
        TestBed.configureTestingModule({
            providers: [
                { provide: AudioEngineService, useValue: engine },
                { provide: NotificationService, useValue: notification },
                { provide: PlayerStreamProbeService, useValue: probe },
            ],
        });
        player = TestBed.inject(PlayerService);
    });

    afterEach(() => {
        localStorage.clear();
        vi.restoreAllMocks();
        TestBed.resetTestingModule();
    });

    it('skips a DRM track and plays the next track in the playlist', async () => {
        player.playPlaylist(playlist, [track1, track2], track1);
        await flushPromises();

        probe.probe.mockRejectedValueOnce(drmError());
        engine.onError?.(mediaError);
        await flushPromises();

        expect(probe.probe).toHaveBeenCalledWith(track1);
        expect(player.currentTrack()?.id).toBe(2);
        expect(player.currentPlaylist()).toEqual(playlist);
        expect(engine.playSource).toHaveBeenLastCalledWith('/api/stream/2?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Ftwo');
        expect(notification.error).not.toHaveBeenCalled();

        const restrictions = TestBed.inject(TrackRestrictionService);
        expect(restrictions.resolve(track1)).toBe('drm');
        expect(restrictions.resolve(track2)).toBeNull();
        expect(player.queue().map((track) => track.id)).toEqual([2]);
    });

    it('rejects replaying a runtime-marked DRM track with a clear notification', async () => {
        player.playPlaylist(playlist, [track1, track2], track1);
        await flushPromises();
        probe.probe.mockRejectedValueOnce(drmError());
        engine.onError?.(mediaError);
        await flushPromises();

        notification.error.mockClear();
        const playSourceCalls = engine.playSource.mock.calls.length;
        await player.play(track1);

        expect(engine.playSource).toHaveBeenCalledTimes(playSourceCalls);
        expect(player.currentTrack()?.id).toBe(2);
        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(notification.error.mock.calls[0]?.[0]).toContain('DRM-protected');
    });

    it('skips when playback rejects directly with a DRM response', async () => {
        engine.playSource.mockRejectedValueOnce(drmError()).mockResolvedValueOnce(undefined);
        player.setQueue([track1, track2]);
        await player.play(track1);
        await flushPromises();

        expect(probe.probe).not.toHaveBeenCalled();
        expect(player.currentTrack()?.id).toBe(2);
        expect(engine.playSource).toHaveBeenLastCalledWith('/api/stream/2?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Ftwo');
        expect(notification.error).not.toHaveBeenCalled();
    });

    it('keeps skipping consecutive DRM tracks until a playable one is found', async () => {
        engine.playSource
            .mockResolvedValueOnce(undefined)
            .mockRejectedValueOnce(mediaError)
            .mockResolvedValueOnce(undefined);
        probe.probe.mockRejectedValueOnce(drmError()).mockRejectedValueOnce(drmError());
        player.playPlaylist(playlist, [track1, track2, track3], track1);
        await flushPromises();

        engine.onError?.(mediaError);
        await flushPromises();

        expect(probe.probe).toHaveBeenNthCalledWith(1, track1);
        expect(probe.probe).toHaveBeenNthCalledWith(2, track2);
        expect(player.currentTrack()?.id).toBe(3);
        expect(engine.playSource).toHaveBeenLastCalledWith('/api/stream/3?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Fthree');
        expect(notification.error).not.toHaveBeenCalled();
    });

    it('stops and notifies when every track in the queue is DRM-protected', async () => {
        engine.playSource.mockResolvedValueOnce(undefined).mockRejectedValueOnce(mediaError);
        probe.probe.mockRejectedValueOnce(drmError()).mockRejectedValueOnce(drmError());
        player.playPlaylist(playlist, [track1, track2], track1);
        await flushPromises();

        engine.onError?.(mediaError);
        await flushPromises();

        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(notification.error.mock.calls[0]?.[0]).toContain('DRM_PROTECTED');
        expect(player.currentTrack()).toBeNull();
        expect(player.loadingTrackId()).toBeNull();
        expect(engine.playSource).toHaveBeenCalledTimes(2);
    });

    it('respects shuffle order when skipping DRM tracks without looping', async () => {
        player.toggleShuffle();
        engine.playSource.mockResolvedValueOnce(undefined).mockRejectedValue(mediaError);
        probe.probe.mockRejectedValue(drmError());
        player.playPlaylist(playlist, [track1, track2, track3], track1);
        await flushPromises();

        engine.onError?.(mediaError);
        await flushPromises();

        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(player.currentTrack()).toBeNull();
        expect(engine.playSource).toHaveBeenCalledTimes(3);
    });

    it('keeps the previous behavior for non-DRM playback errors', async () => {
        probe.probe.mockRejectedValueOnce(new HttpErrorResponse({
            status: 422,
            error: { error: 'Unsupported HLS encryption', code: 'UNSUPPORTED_ENCRYPTION' },
            url: '/api/stream/1/probe',
        }));
        player.playPlaylist(playlist, [track1, track2], track1);
        await flushPromises();

        engine.onError?.(mediaError);
        await flushPromises();

        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(player.currentTrack()).toBeNull();
        expect(engine.playSource).toHaveBeenCalledTimes(1);
    });
});
