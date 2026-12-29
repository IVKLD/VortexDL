import { PlayableTrack } from '@shared/models/music-track.model';

export interface WaveformRect {
    x: number;
    y: number;
    width: number;
    height: number;
}

export const WAVEFORM_VIEWBOX_WIDTH = 720;
export const WAVEFORM_VIEWBOX_HEIGHT = 100;
export const WAVEFORM_BAR_COUNT = 72;

export function isSoundCloudTrack(track: PlayableTrack): boolean {
    const url = track.permalinkUrl ?? track.sourceUrl;
    return !!url && /soundcloud\.(?:com|cloud)/i.test(url);
}

export function buildWaveformBars(
    samples: readonly number[],
    barCount = WAVEFORM_BAR_COUNT
): WaveformRect[] {
    if (!samples.length || barCount <= 0) {
        return [];
    }

    const sampleStep = samples.length / barCount;
    const barStep = WAVEFORM_VIEWBOX_WIDTH / barCount;
    const barWidth = Math.max(1, barStep * 0.6);
    const rects: WaveformRect[] = [];

    for (let i = 0; i < barCount; i++) {
        const start = Math.floor(i * sampleStep);
        const end = Math.max(start + 1, Math.floor((i + 1) * sampleStep));
        let max = 0;

        for (let j = start; j < end && j < samples.length; j++) {
            const value = samples[j] ?? 0;
            if (value > max) {
                max = value;
            }
        }

        const height = Math.max(6, Math.min(WAVEFORM_VIEWBOX_HEIGHT, max * WAVEFORM_VIEWBOX_HEIGHT));
        rects.push({
            x: Number((i * barStep + (barStep - barWidth) / 2).toFixed(2)),
            y: Number((WAVEFORM_VIEWBOX_HEIGHT - height).toFixed(2)),
            width: Number(barWidth.toFixed(2)),
            height: Number(height.toFixed(2)),
        });
    }

    return rects;
}

export const SKELETON_WAVEFORM_BARS = buildWaveformBars(
    Array.from({ length: WAVEFORM_BAR_COUNT }, (_, i) => 0.35 + 0.3 * Math.abs(Math.sin(i * 0.55)))
);
