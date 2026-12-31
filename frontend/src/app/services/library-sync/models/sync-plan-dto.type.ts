import { ConflictDto } from './conflict-dto.type';
import { SyncRelation } from './sync-relation.enum';

export interface SyncPlanDto {
    peerId: string;
    peerName: string;
    relation: SyncRelation;
    hasBase: boolean;
    localTracks: number;
    remoteTracks: number;
    toLocalWrite: number;
    toLocalDelete: number;
    toRemoteWrite: number;
    toRemoteDelete: number;
    conflicts: ConflictDto[];
}
