import { PlayableTrack } from '@shared/models/playable-track.type';
import { TrackRestriction } from '@shared/models/track-restriction.enum';

export interface SearchTrackItemRdo extends PlayableTrack {
    duration: number | null;
    playbackCount: number | null;
    genre: string | null;
    restriction?: TrackRestriction | null;
}
