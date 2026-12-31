import { SyncRelation } from '@app/services/models/sync-relation.type';

export interface PeerStatusDto {
    deviceId: string;
    name: string;
    kind: string;
    tracks: number;
    relation: SyncRelation;
    updatedAt: number;
    lastSyncedAt: number;
}
