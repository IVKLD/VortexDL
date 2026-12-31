import { Component, computed, inject } from '@angular/core';
import { DatePipe, NgOptimizedImage } from '@angular/common';
import { MAT_DIALOG_DATA, MatDialogActions, MatDialogClose, MatDialogContent, MatDialogTitle } from '@angular/material/dialog';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { MatTooltip } from '@angular/material/tooltip';
import { FileSizePipe } from '@shared/pipes/file-size.pipe';
import { FormatBadgeComponent } from '@shared/components/format-badge/format-badge.component';
import { PlayerService } from '@app/services/player/player.service';
import { TrackActionsService } from '@app/services/library/track-actions.service';
import { MusicLibraryState } from '@app/services/library/music-library.state';
import { isSameTrackId } from '@shared/utils/is-same-track-id.util';

@Component({
    selector: 'app-music-detail-modal',
    imports: [
        MatIconButton,
        MatIcon,
        MatTooltip,
        NgOptimizedImage,
        MatDialogClose,
        MatDialogContent,
        MatDialogActions,
        FileSizePipe,
        DatePipe,
        MatDialogTitle,
        FormatBadgeComponent,
    ],
    templateUrl: './music-detail-modal.html',
    styleUrl: './music-detail-modal.scss',
})
export class MusicDetailModal {
    protected readonly actions = inject(TrackActionsService);
    protected readonly state = inject(MusicLibraryState);
    protected readonly player = inject(PlayerService);

    public readonly track: PlayableTrack = inject(MAT_DIALOG_DATA);
    protected readonly AudioFormat = AudioFormat;

    protected readonly isPlaying = computed(() => isSameTrackId(this.player.playingTrackId(), this.track.id));
    protected readonly isLocalTrack = computed(() => this.state.isTrackLocal(this.track.id));
}
