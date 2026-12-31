import { TestBed } from '@angular/core/testing';
import { AudioEngineService } from './audio-engine.service';

class FakeAudio extends EventTarget {
    private playedRanges: [number, number][] = [];

    public src = '';
    public currentTime = 0;
    public duration = Number.NaN;
    public readyState = 0;
    public volume = 1;
    public ended = false;
    public paused = true;
    public error: MediaError | null = null;

    public readonly play = vi.fn().mockResolvedValue(undefined);
    public readonly pause = vi.fn();
    public readonly load = vi.fn();
    public readonly removeAttribute = vi.fn((name: string) => {
        if (name === 'src') {
            this.src = '';
            this.currentTime = 0;
            this.duration = Number.NaN;
            this.readyState = 0;
            this.ended = false;
        }
    });

    public get played(): TimeRanges {
        const ranges = this.playedRanges;
        return {
            length: ranges.length,
            start: (index: number) => ranges[index]?.[0] ?? 0,
            end: (index: number) => ranges[index]?.[1] ?? 0,
            item: (index: number) => ranges[index]?.[1] ?? 0,
        } as TimeRanges;
    }

    public setPlayed(ranges: [number, number][]): void {
        this.playedRanges = ranges;
    }
}

function loadMetadata(audio: FakeAudio, duration: number): void {
    audio.duration = duration;
    audio.readyState = 4;
    audio.dispatchEvent(new Event('loadedmetadata'));
}

describe('AudioEngineService', () => {
    let engine: AudioEngineService;
    let audio: FakeAudio;
    let audioInstances: FakeAudio[];

    beforeEach(() => {
        vi.useFakeTimers();
        audioInstances = [];
        vi.stubGlobal('Audio', function FakeAudioConstructor() {
            const instance = new FakeAudio();
            audioInstances.push(instance);
            return instance;
        });
        TestBed.configureTestingModule({});
        engine = TestBed.inject(AudioEngineService);
        audio = audioInstances[0]!;
    });

    afterEach(() => {
        vi.useRealTimers();
        vi.unstubAllGlobals();
        TestBed.resetTestingModule();
    });

    it('ignores seek until metadata is loaded', async () => {
        await engine.playSource('/api/stream/1');
        engine.seek(30);

        expect(audio.currentTime).toBe(0);

        loadMetadata(audio, 120);
        engine.seek(30);
        expect(audio.currentTime).toBe(30);
        expect(engine.duration()).toBe(0);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(120);
    });

    it('clamps seek to the loaded media duration', () => {
        loadMetadata(audio, 120);

        engine.seek(119.9);
        expect(audio.currentTime).toBe(119.9);

        engine.seek(200);
        expect(audio.currentTime).toBe(120);

        engine.seek(30);
        expect(audio.currentTime).toBe(30);

        engine.seek(-1);
        expect(audio.currentTime).toBe(30);

        engine.seek(Number.NaN);
        expect(audio.currentTime).toBe(30);
    });

    it('queues the last valid seek, clamps it on metadata, and keeps progress while pending', async () => {
        await engine.playSource('/api/stream/1');
        engine.seek(Number.NaN);
        engine.seek(-5);
        engine.seek(Number.POSITIVE_INFINITY);
        expect(engine.progress()).toBe(0);

        engine.seek(45);
        engine.seek(200);
        expect(engine.progress()).toBe(200);

        audio.dispatchEvent(new Event('timeupdate'));
        expect(engine.progress()).toBe(200);

        audio.duration = 120;
        audio.dispatchEvent(new Event('durationchange'));
        expect(audio.currentTime).toBe(120);
        expect(engine.progress()).toBe(120);
        expect(engine.duration()).toBe(0);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(120);
    });

    it('applies the last pending seek on loadedmetadata', async () => {
        await engine.playSource('/api/stream/1');
        engine.seek(10);
        engine.seek(25);
        expect(engine.progress()).toBe(25);

        loadMetadata(audio, 120);
        expect(audio.currentTime).toBe(25);
        expect(engine.progress()).toBe(25);
    });

    it('clears a pending seek on stop and source change', async () => {
        await engine.playSource('/api/stream/1');
        engine.seek(30);
        engine.stop();
        loadMetadata(audio, 120);
        expect(audio.currentTime).toBe(0);
        expect(engine.progress()).toBe(0);

        audio.duration = Number.NaN;
        audio.readyState = 0;
        await engine.playSource('/api/stream/2');
        engine.seek(40);
        expect(engine.progress()).toBe(40);
        await engine.playSource('/api/stream/3');
        expect(engine.progress()).toBe(0);
        loadMetadata(audio, 120);
        expect(audio.currentTime).toBe(0);
        expect(engine.progress()).toBe(0);
    });

    it('resets playback state on stop and source change', async () => {
        loadMetadata(audio, 120);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(120);

        engine.stop();
        expect(engine.duration()).toBe(0);

        engine.seek(30);
        expect(audio.currentTime).toBe(0);

        await engine.playSource('/api/stream/2');
        expect(engine.progress()).toBe(0);
    });

    it('auto-advances after playback reaches the end, including after seeking', () => {
        const onEnded = vi.fn();
        engine.onEnded = onEnded;
        loadMetadata(audio, 120);

        audio.setPlayed([[0, 120]]);
        audio.ended = true;
        audio.dispatchEvent(new Event('ended'));
        expect(onEnded).toHaveBeenCalledTimes(1);

        audio.setPlayed([[0, 0.2], [119.9, 120]]);
        audio.dispatchEvent(new Event('ended'));
        expect(onEnded).toHaveBeenCalledTimes(2);

        audio.setPlayed([[119, 120]]);
        audio.dispatchEvent(new Event('ended'));
        expect(onEnded).toHaveBeenCalledTimes(3);
    });

    it('hides a provisional duration until it stays stable', async () => {
        await engine.playSource('/api/stream/1');
        audio.duration = 15.209;
        audio.readyState = 1;
        audio.dispatchEvent(new Event('durationchange'));
        audio.dispatchEvent(new Event('loadedmetadata'));
        vi.advanceTimersByTime(300);
        expect(engine.duration()).toBe(0);

        audio.duration = 303.772;
        audio.readyState = 4;
        audio.dispatchEvent(new Event('durationchange'));
        vi.advanceTimersByTime(499);
        expect(engine.duration()).toBe(0);
        vi.advanceTimersByTime(1);
        expect(engine.duration()).toBe(303.772);
    });

    it('keeps the settled duration while a new value is settling', async () => {
        loadMetadata(audio, 120);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(120);

        audio.duration = 130;
        audio.dispatchEvent(new Event('durationchange'));
        expect(engine.duration()).toBe(120);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(130);
    });

    it('clamps seek to the real audio duration while display duration is settling', () => {
        loadMetadata(audio, 120);
        expect(engine.duration()).toBe(0);

        engine.seek(200);
        expect(audio.currentTime).toBe(120);
        vi.advanceTimersByTime(500);
        expect(engine.duration()).toBe(120);
    });

    it('cancels a pending duration update on stop', () => {
        loadMetadata(audio, 120);
        engine.stop();
        vi.advanceTimersByTime(1000);
        expect(engine.duration()).toBe(0);
    });
});
