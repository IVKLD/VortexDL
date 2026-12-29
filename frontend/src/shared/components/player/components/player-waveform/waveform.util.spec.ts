import { PlayableTrack } from '@shared/models/music-track.model';
import { buildWaveformBars, isSoundCloudTrack, WAVEFORM_VIEWBOX_WIDTH } from './waveform.util';

describe('waveform.util', () => {
    it('builds fixed-height bars from samples and rejects empty input', () => {
        expect(buildWaveformBars([])).toEqual([]);

        const bars = buildWaveformBars([0, 0.5, 1, 0.25], 4);
        expect(bars).toHaveLength(4);
        expect(bars.map((bar) => bar.height)).toEqual([6, 50, 100, 25]);
        expect(bars.every((bar) => bar.x >= 0 && bar.x + bar.width <= WAVEFORM_VIEWBOX_WIDTH)).toBe(true);
        expect(bars.every((bar) => bar.y + bar.height <= 100)).toBe(true);
    });

    it('returns default number of bars for long sample arrays', () => {
        const samples = Array.from({ length: 1800 }, (_, i) => (i % 10) / 10);
        const bars = buildWaveformBars(samples);
        expect(bars).toHaveLength(72);
    });

    it('detects SoundCloud tracks by permalink or source url', () => {
        const base: PlayableTrack = { id: 1, artist: 'A', title: 'T' };
        expect(isSoundCloudTrack({ ...base, permalinkUrl: 'https://soundcloud.com/a/t' })).toBe(true);
        expect(isSoundCloudTrack({ ...base, sourceUrl: 'https://soundcloud.com/a/t' })).toBe(true);
        expect(isSoundCloudTrack({ ...base, permalinkUrl: 'https://www.youtube.com/watch?v=abc' })).toBe(false);
        expect(isSoundCloudTrack(base)).toBe(false);
    });
});
