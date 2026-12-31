import { DatePipe } from '@angular/common';
import { Component, inject } from '@angular/core';
import { MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { SyncRelation } from '@app/services/library-sync/models/sync-relation.enum';
import { LibrarySyncState } from '../../library-sync.state';
import { RELATION_LABELS } from './constants/relation-labels.constant';

@Component({
    selector: 'app-library-sync-status',
    imports: [DatePipe, MatIcon, MatIconButton],
    templateUrl: './library-sync-status.component.html',
    styleUrl: './library-sync-status.component.scss',
})
export class LibrarySyncStatusComponent {
    protected readonly state = inject(LibrarySyncState);

    protected relationLabel(relation: SyncRelation): string {
        return RELATION_LABELS[relation];
    }
}
