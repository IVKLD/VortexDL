import { PlayableTrack } from '@shared/models/playable-track.type';

export type RestrictableTrack = Pick<PlayableTrack, 'id' | 'restriction'>;
