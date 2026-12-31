import {Component, computed, inject} from '@angular/core';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { MusicTrack } from '@shared/models/music-track.type';
import {MusicCard} from '@shared/components/music-card/music-card';
import {MusicLibraryState} from '@app/services/library/music-library.state';
import {MusicDetailModalService} from '@app/services/library/music-detail-modal.service';
import {PlayerService} from '@app/services/player/player.service';
import {TrackActionsService} from '@app/services/library/track-actions.service';
import {TrackRestrictionService} from '@app/services/restrictions/track-restriction.service';
import {trackRestrictionTooltip} from '@shared/utils/track-restriction-tooltip.util';
import {isSameTrackId} from '@shared/utils/is-same-track-id.util';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective
} from '@rx-angular/template/virtual-scrolling';
import {MatIcon} from '@angular/material/icon';
import {SelectionBar} from '@shared/components/selection-bar/selection-bar';
import {MatMenuModule} from '@angular/material/menu';
import {EmptyPaneComponent} from '@shared/components/empty-pane/empty-pane';
import {SearchSkeletonComponent} from '../search-view/components/search-skeleton/search-skeleton';
import {ListViewShellComponent} from '@shared/components/list-view-shell/list-view-shell';
import {FileSizePipe} from '@shared/pipes/file-size.pipe';
import {MatIconButton} from '@angular/material/button';
import {DragSelectDirective} from '@shared/directives/drag-select/drag-select.directive';
import {PlatformChipComponent} from '@shared/components/platform-chip/platform-chip.component';
import {PlatformPipe} from '@shared/pipes/platform.pipe';
import {FormatBadgeComponent} from '@shared/components/format-badge/format-badge.component';

@Component({
    selector: 'app-music-tracks-view',
    imports: [
        MusicCard,
        RxVirtualScrollViewportComponent,
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollWindowDirective,
        MatIcon,
        SelectionBar,
        MatMenuModule,
        FileSizePipe,
        MatIconButton,
        SearchSkeletonComponent,
        EmptyPaneComponent,
        ListViewShellComponent,
        DragSelectDirective,
        PlatformChipComponent,
        PlatformPipe,
        FormatBadgeComponent,
    ],
    templateUrl: './music-tracks-view.html',
    styleUrl: './music-tracks-view.scss',
})
export class MusicTracksView {
    protected readonly actions = inject(TrackActionsService);
    protected readonly details = inject(MusicDetailModalService);
    protected readonly state = inject(MusicLibraryState);
    protected readonly player = inject(PlayerService);
    protected readonly restrictions = inject(TrackRestrictionService);

    protected readonly AudioFormat = AudioFormat;
    protected readonly isSameTrackId = isSameTrackId;
    protected readonly tracks = this.state.sortedTracks;

    protected readonly activeTrackId = computed(() => this.player.currentTrack()?.id);

    protected playTrack(track: MusicTrack) {
        this.player.setQueue(this.tracks());
        this.player.play(track);
    }

    protected restrictionTooltip(track: MusicTrack): string {
        return trackRestrictionTooltip(this.restrictions.resolve(track));
    }

    protected deleteSelected() {
        this.actions.delete(this.state.selection.ids());
    }
}
