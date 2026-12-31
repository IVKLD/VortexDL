import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { NotificationService } from './notification.service';
import { AudioEngineService } from './player/audio-engine.service';
import { PlayerStreamProbeService } from './player/stream-probe.service';
import { PlayerService } from './player.service';

class AudioEngineMock {
    public readonly isPlaying = signal(false);
    public readonly progress = signal(0);
    public readonly duration = signal(0);
    public readonly volume = signal(0.2);
    public readonly audio = { currentTime: 0, src: '', duration: Number.NaN };
    public onEnded?: () => void;
    public onError?: (err: unknown) => void;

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

describe('PlayerService playlist context', () => {
    let player: PlayerService;
    let engine: AudioEngineMock;

    beforeEach(() => {
        localStorage.clear();
        engine = new AudioEngineMock();
        TestBed.configureTestingModule({
            providers: [
                { provide: AudioEngineService, useValue: engine },
                {
                    provide: NotificationService,
                    useValue: { error: vi.fn(), info: vi.fn(), success: vi.fn() },
                },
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
        TestBed.resetTestingModule();
    });

    it('stores playlist context on play and clears it when queue is replaced', async () => {
        player.playPlaylist(playlist, [track1, track2]);
        await Promise.resolve();

        expect(player.currentTrack()?.id).toBe(1);
        expect(player.currentPlaylist()).toEqual(playlist);
        expect(player.queue().map((track) => track.id)).toEqual([1, 2]);
        expect(engine.playSource).toHaveBeenCalledWith('/api/stream/1?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Fone');

        player.setQueue([track2]);
        expect(player.currentPlaylist()).toBeNull();
    });

    it('restarts the current first track on repeated Play all instead of pausing', async () => {
        player.playPlaylist(playlist, [track1, track2]);
        await Promise.resolve();
        engine.isPlaying.set(true);

        player.playPlaylist(playlist, [track1, track2]);

        expect(engine.seek).toHaveBeenCalledWith(0);
        expect(engine.playSource).toHaveBeenCalledTimes(1);
        expect(engine.isPlaying()).toBe(true);
        expect(player.currentPlaylist()).toEqual(playlist);
    });

    it('starts a specific playlist track and keeps playlist context', async () => {
        player.playPlaylist(playlist, [track1, track2], track2);
        await Promise.resolve();

        expect(player.currentTrack()?.id).toBe(2);
        expect(player.currentPlaylist()).toEqual(playlist);
        expect(engine.playSource).toHaveBeenCalledWith('/api/stream/2?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Ftwo');
    });

    it('advances to the next playlist track after the current track ends', async () => {
        player.playPlaylist(playlist, [track1, track2], track1);
        await Promise.resolve();

        engine.onEnded?.();
        await Promise.resolve();

        expect(player.currentTrack()?.id).toBe(2);
        expect(player.currentPlaylist()).toEqual(playlist);
        expect(engine.stop).toHaveBeenCalled();
        expect(engine.playSource).toHaveBeenLastCalledWith('/api/stream/2?url=https%3A%2F%2Fsoundcloud.com%2Fartist%2Ftwo');
    });

    it('advances to the other playlist track after ended when shuffle is enabled', async () => {
        player.toggleShuffle();
        player.playPlaylist(playlist, [track1, track2], track1);
        await Promise.resolve();

        engine.onEnded?.();
        await Promise.resolve();

        expect(player.currentTrack()?.id).toBe(2);
        expect(player.currentPlaylist()).toEqual(playlist);
    });

    it('prefers actual audio duration after metadata loads and falls back to track metadata', async () => {
        const withDuration = { ...track2, duration: 200_000 };
        player.playPlaylist(playlist, [track1, withDuration], withDuration);
        await Promise.resolve();

        expect(player.duration()).toBe(200);

        engine.duration.set(180);
        expect(player.duration()).toBe(180);
    });

    it('seeks with the real audio duration instead of track metadata', async () => {
        const withDuration = { ...track2, duration: 200_000 };
        player.playPlaylist(playlist, [track1, withDuration], withDuration);
        await Promise.resolve();

        engine.audio.duration = 180;
        expect(player.seekDuration()).toBe(180);

        engine.audio.duration = Number.NaN;
        expect(player.seekDuration()).toBe(200);
    });

    it('keeps metadata duration when audio differs only by rounding', async () => {
        const withDuration = { ...track2, duration: 30_000 };
        player.playPlaylist(playlist, [track1, withDuration], withDuration);
        await Promise.resolve();

        engine.duration.set(29.753);
        expect(player.duration()).toBe(30);
    });
});
