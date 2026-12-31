import { GitStatusDto } from './git-status-dto.type';
import { PeerStatusDto } from './peer-status-dto.type';

export interface LibrarySyncStatus {
    deviceId: string;
    deviceName: string;
    clock: Record<string, number>;
    localTracks: number;
    invalidTracks: number;
    git: GitStatusDto;
    peers: PeerStatusDto[];
}
