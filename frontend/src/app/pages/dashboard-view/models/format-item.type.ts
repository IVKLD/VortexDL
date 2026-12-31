import { AudioFormat } from '@shared/models/audio-format.enum';

export type FormatItem = {
    format: AudioFormat;
    count: number;
    percentage: number;
    color: string;
    sizeBytes?: number;
};
