import { AudioFormat } from '@shared/models/audio-format.enum';
import { PlayableTrack } from '@shared/models/playable-track.type';

export interface MusicTrack extends PlayableTrack {
    format: AudioFormat;
    createdAt: number;
    size: number;
}
