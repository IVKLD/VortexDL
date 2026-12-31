import { SyncRelation } from '@app/services/library-sync/models/sync-relation.enum';

export const RELATION_LABELS: Record<SyncRelation, string> = {
    [SyncRelation.LocalNewer]: 'Local newer',
    [SyncRelation.RemoteNewer]: 'Peer newer',
    [SyncRelation.Same]: 'In sync',
    [SyncRelation.Diverged]: 'Diverged',
    [SyncRelation.Unknown]: 'Unknown',
};
