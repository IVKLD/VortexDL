import { ConflictReason } from '@app/services/models/conflict-reason.type';
import { ManifestEntry } from '@app/services/models/manifest-entry.type';

export interface ConflictDto {
    key: string;
    artist: string;
    title: string;
    reason: ConflictReason;
    local: ManifestEntry | null;
    remote: ManifestEntry | null;
}
