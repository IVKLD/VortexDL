import { AudioFormat } from '@shared/models/audio-format.enum';
import { TrackRestriction } from '@shared/models/track-restriction.enum';

export interface PlayableTrack {
    id: number;
    artist: string;
    title: string;
    artworkUrl?: string;
    sourceUrl?: string;
    permalinkUrl?: string;
    streamUrl?: string;
    format?: AudioFormat;
    createdAt?: number;
    size?: number;
    duration?: number | null;
    restriction?: TrackRestriction | null;
}
