import { WaveformRect } from '@shared/components/player/components/player-waveform/models/waveform-rect.type';
import { WAVEFORM_BAR_COUNT } from '../constants/waveform-bar-count.constant';
import { WAVEFORM_VIEWBOX_HEIGHT } from '../constants/waveform-viewbox-height.constant';
import { WAVEFORM_VIEWBOX_WIDTH } from '../constants/waveform-viewbox-width.constant';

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
