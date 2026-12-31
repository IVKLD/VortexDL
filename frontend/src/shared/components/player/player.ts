import { Component, inject } from '@angular/core';
import { MusicLibraryState } from '@app/services/library/music-library.state';
import { PlayerService } from '@app/services/player/player.service';
import { TrackActionsService } from '@app/services/library/track-actions.service';
import { MusicDetailModalService } from '@app/services/library/music-detail-modal.service';
import { PlayerControlsComponent } from './components/player-controls/player-controls.component';
import { PlayerInfoComponent } from './components/player-info/player-info.component';
import { PlayerVolumeComponent } from './components/player-volume/player-volume.component';
import { PlayerWaveformComponent } from './components/player-waveform/player-waveform.component';
import { TrackActions } from './components/track-actions/track-actions';

@Component({
    selector: 'app-player',
    imports: [
        PlayerInfoComponent,
        PlayerControlsComponent,
        TrackActions,
        PlayerVolumeComponent,
        PlayerWaveformComponent
    ],
    templateUrl: './player.html',
    styleUrl: './player.scss',
})
export class PlayerComponent {
    protected readonly actions = inject(TrackActionsService);
    protected readonly player = inject(PlayerService);
    protected readonly tracksState = inject(MusicLibraryState);
    protected readonly details = inject(MusicDetailModalService);
}
