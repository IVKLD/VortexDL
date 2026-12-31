import { ConflictReason } from '@shared/models/conflict-reason.enum';
import { ManifestEntry } from './manifest-entry.type';

export interface ConflictDto {
    key: string;
    artist: string;
    title: string;
    reason: ConflictReason;
    local: ManifestEntry | null;
    remote: ManifestEntry | null;
}
