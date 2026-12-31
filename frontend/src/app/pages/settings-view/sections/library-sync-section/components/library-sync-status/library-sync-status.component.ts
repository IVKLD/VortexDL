import { DatePipe } from '@angular/common';
import { Component, inject } from '@angular/core';
import { MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { type SyncRelation } from '@app/services/models/sync-relation.type';
import { LibrarySyncState } from '../../library-sync.state';

@Component({
    selector: 'app-library-sync-status',
    imports: [DatePipe, MatIcon, MatIconButton],
    templateUrl: './library-sync-status.component.html',
    styleUrl: './library-sync-status.component.scss',
})
export class LibrarySyncStatusComponent {
    protected readonly state = inject(LibrarySyncState);

    protected relationLabel(relation: SyncRelation): string {
        switch (relation) {
            case 'localNewer':
                return 'Local newer';
            case 'remoteNewer':
                return 'Peer newer';
            case 'same':
                return 'In sync';
            case 'diverged':
                return 'Diverged';
            case 'unknown':
                return 'Unknown';
            default:
                return relation;
        }
    }
}
