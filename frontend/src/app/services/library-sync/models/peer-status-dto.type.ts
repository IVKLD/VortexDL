import { SyncRelation } from './sync-relation.enum';

export interface PeerStatusDto {
    deviceId: string;
    name: string;
    kind: string;
    tracks: number;
    relation: SyncRelation;
    updatedAt: number;
    lastSyncedAt: number;
}
