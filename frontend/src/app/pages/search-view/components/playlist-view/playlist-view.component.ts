import { Component, computed, inject, input, output } from '@angular/core';
import { NgOptimizedImage } from '@angular/common';
import { MatButton, MatIconButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { MatTooltip } from '@angular/material/tooltip';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective,
} from '@rx-angular/template/virtual-scrolling';
import { PlayerService } from '@app/services/player.service';
import { TrackActionsService } from '@app/services/track-actions.service';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { PlatformChipComponent } from '@shared/components/platform-chip/platform-chip.component';
import { DurationPipe } from '@shared/pipes/duration.pipe';
import { PlatformPipe } from '@shared/pipes/platform.pipe';
import { PlaylistSummary, SearchTrackItemRdo } from '../../models/search-view.model';
import { SearchResultItemComponent } from '../search-result-item/search-result-item';
import { SearchSkeletonComponent } from '../search-skeleton/search-skeleton';

@Component({
    selector: 'app-playlist-view',
    imports: [
        NgOptimizedImage,
        MatButton,
        MatIconButton,
        MatIcon,
        MatProgressSpinner,
        MatTooltip,
        RxVirtualScrollViewportComponent,
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollWindowDirective,
        EmptyPaneComponent,
        PlatformChipComponent,
        DurationPipe,
        PlatformPipe,
        SearchResultItemComponent,
        SearchSkeletonComponent,
    ],
    templateUrl: './playlist-view.component.html',
    styleUrl: './playlist-view.component.scss',
})
export class PlaylistViewComponent {
    private readonly actions = inject(TrackActionsService);
    protected readonly player = inject(PlayerService);

    public readonly playlist = input.required<PlaylistSummary>();
    public readonly tracks = input<SearchTrackItemRdo[]>([]);
    public readonly loading = input<boolean>(false);
    public readonly downloadedIds = input.required<ReadonlySet<number>>();
    public readonly downloadingIds = input.required<ReadonlySet<number>>();

    protected readonly totalDurationMs = computed(() => {
        const tracks = this.tracks();
        const total = tracks.reduce((sum, track) => sum + (track.duration ?? 0), 0);
        return total > 0 ? total : (this.playlist().durationMs ?? 0);
    });

    public readonly back = output<void>();

    protected onPlayTrack(track: SearchTrackItemRdo): void {
        this.player.playPlaylist(this.playlist(), this.tracks(), track);
    }

    protected playAll(): void {
        this.player.playPlaylist(this.playlist(), this.tracks());
    }

    protected downloadTrack(track: SearchTrackItemRdo): void {
        this.actions.enqueueDownload(track);
    }

    protected downloadDirect(track: SearchTrackItemRdo): void {
        this.actions.downloadDirect(track);
    }

    protected deleteTrack(track: SearchTrackItemRdo): void {
        this.actions.delete([track.id]);
    }
}
