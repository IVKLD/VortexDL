import { inject, Injectable } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { MusicDetailModal } from '@shared/components/music-detail-modal/music-detail-modal';

@Injectable({ providedIn: 'root' })
export class MusicDetailModalService {
    private readonly _dialog = inject(MatDialog);

    public open(track: PlayableTrack) {
        this._dialog.open(MusicDetailModal, {
            data: track,
            maxWidth: '500px',
            width: '100%',
        });
    }
}
