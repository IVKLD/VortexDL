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

function track(id: number, restriction?: PlayableTrack['restriction']): PlayableTrack {
    return {
        id,
        artist: 'Artist',
        title: `Track ${id}`,
        permalinkUrl: `https://soundcloud.com/artist/${id}`,
        restriction,
    };
}

function flushPromises(): Promise<void> {
    return Promise.resolve().then(() => Promise.resolve());
}

describe('PlayerService track restrictions', () => {
    let player: PlayerService;
    let engine: AudioEngineMock;
    let notification: {
        error: ReturnType<typeof vi.fn>;
        info: ReturnType<typeof vi.fn>;
        success: ReturnType<typeof vi.fn>;
    };

    beforeEach(() => {
        localStorage.clear();
        engine = new AudioEngineMock();
        notification = { error: vi.fn(), info: vi.fn(), success: vi.fn() };
        TestBed.configureTestingModule({
            providers: [
                { provide: AudioEngineService, useValue: engine },
                { provide: NotificationService, useValue: notification },
                {
                    provide: PlayerStreamProbeService,
                    useValue: { probe: vi.fn().mockResolvedValue(undefined) },
                },
            ],
        });
        player = TestBed.inject(PlayerService);
    });

    afterEach(() => {
        localStorage.clear();
        vi.restoreAllMocks();
        TestBed.resetTestingModule();
    });

    it('filters DRM and Go+ tracks from setQueue while keeping previews playable', () => {
        const drm = track(1, 'drm');
        const goPlus = track(2, 'go_plus');
        const preview = track(3, null);
        const playable = track(4);

        player.setQueue([drm, goPlus, preview, playable]);

        expect(player.queue().map((item) => item.id)).toEqual([3, 4]);
    });

    it('starts the first playable track in a playlist and excludes restricted tracks', async () => {
        const drm = track(1, 'drm');
        const goPlus = track(2, 'go_plus');
        const playable = track(3, null);

        player.playPlaylist(playlist, [drm, goPlus, playable]);
        await flushPromises();

        expect(player.currentTrack()?.id).toBe(3);
        expect(player.queue().map((item) => item.id)).toEqual([3]);
        expect(engine.playSource).toHaveBeenCalledWith('/api/stream/3?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2F3');
        expect(notification.error).not.toHaveBeenCalled();
    });

    it('rejects a restricted playlist row without starting playback', async () => {
        const drm = track(1, 'drm');
        const playable = track(2);

        player.playPlaylist(playlist, [drm, playable], drm);
        await flushPromises();

        expect(player.currentTrack()).toBeNull();
        expect(player.queue()).toEqual([]);
        expect(engine.playSource).not.toHaveBeenCalled();
        expect(notification.error).toHaveBeenCalledTimes(1);
        expect(notification.error.mock.calls[0]?.[0]).toContain('DRM-protected');
    });

    it('does not queue or play when every playlist track is restricted', () => {
        const drm = track(1, 'drm');
        const goPlus = track(2, 'go_plus');

        player.playPlaylist(playlist, [drm, goPlus]);

        expect(player.currentTrack()).toBeNull();
        expect(player.queue()).toEqual([]);
        expect(engine.playSource).not.toHaveBeenCalled();
        expect(notification.error.mock.calls[0]?.[0]).toContain('DRM-protected');
    });

    it('rejects direct playback of DRM and Go+ tracks with clear notifications', async () => {
        const drm = track(1, 'drm');
        const goPlus = track(2, 'go_plus');

        await player.play(drm);
        await player.play(goPlus);

        expect(player.currentTrack()).toBeNull();
        expect(engine.playSource).not.toHaveBeenCalled();
        expect(notification.error).toHaveBeenCalledTimes(2);
        expect(notification.error.mock.calls[0]?.[0]).toContain('DRM-protected');
        expect(notification.error.mock.calls[1]?.[0]).toContain('Requires SoundCloud Go+ subscription');
    });

    it('reactively removes a runtime-marked DRM track from an existing queue', () => {
        const track1 = track(1);
        const track2 = track(2);
        player.setQueue([track1, track2]);
        const restrictions = TestBed.inject(TrackRestrictionService);

        expect(player.queue().map((item) => item.id)).toEqual([1, 2]);
        restrictions.markDrm(track1.id);

        expect(restrictions.resolve(track1)).toBe('drm');
        expect(player.queue().map((item) => item.id)).toEqual([2]);
    });
});
