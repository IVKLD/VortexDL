import { Component, computed, inject, input, output } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { MatMenuModule } from '@angular/material/menu';
import { MusicCard } from '@shared/components/music-card/music-card';
import { TrackRestrictionBadgeComponent } from '@shared/components/track-restriction-badge/track-restriction-badge.component';
import { DurationPipe } from '@shared/pipes/duration.pipe';
import { CompactNumberPipe } from '@shared/pipes/compact-number.pipe';
import { PlatformChipComponent } from '@shared/components/platform-chip/platform-chip.component';
import { PlatformPipe } from '@shared/pipes/platform.pipe';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { TrackRestrictionService } from '@app/services/track-restriction.service';
import { PlayerService } from '@app/services/player.service';
import { DownloadTrackingService } from '@app/services/download-tracking.service';
import { TrackActionsService } from '@app/services/track-actions.service';
import { MusicTracksViewState } from '@app/pages/music-tracks-view/music-tracks-view.state';
import { MusicDetailModalService } from '@app/pages/music-tracks-view/music-detail-modal/music-detail-modal.service';
import { isSameTrackId } from '@shared/utils/is-same-track-id.util';
import { trackRestrictionTooltip } from '@shared/utils/track-restriction-tooltip.util';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';

@Component({
    selector: 'app-search-result-item',
    imports: [
        MusicCard,
        MatIcon,
        MatIconButton,
        MatProgressSpinner,
        DurationPipe,
        CompactNumberPipe,
        MatMenuModule,
        PlatformChipComponent,
        PlatformPipe,
        TrackRestrictionBadgeComponent,
    ],
    templateUrl: './search-result-item.html',
    styleUrl: './search-result-item.scss',
})
export class SearchResultItemComponent {
    private readonly _player = inject(PlayerService);
    private readonly _restrictions = inject(TrackRestrictionService);
    private readonly _state = inject(MusicTracksViewState);
    private readonly _tracking = inject(DownloadTrackingService);
    private readonly _actions = inject(TrackActionsService);
    private readonly _details = inject(MusicDetailModalService);

    readonly track = input.required<SearchTrackItemRdo>();

    protected readonly isPlaying = computed(() =>
        isSameTrackId(this._player.playingTrackId(), this.track().id)
    );
    protected readonly isLoadingStream = computed(() =>
        isSameTrackId(this._player.loadingTrackId(), this.track().id)
    );
    protected readonly isDownloaded = computed(() => this._state.trackIds().has(this.track().id));
    protected readonly isDownloading = computed(() =>
        this._tracking.activeDownloads().some((download) => download.id === this.track().id)
    );
    protected readonly restriction = computed(() => this._restrictions.resolve(this.track()));
    protected readonly isRestricted = computed(() => this.restriction() !== null);
    protected readonly restrictionTooltip = computed(() =>
        trackRestrictionTooltip(this.restriction())
    );
    protected readonly showGenre = computed(() => {
        const genre = this.track().genre?.toLowerCase();
        return Boolean(genre) && genre !== SearchProvider.YouTube && genre !== SearchProvider.SoundCloud;
    });

    readonly playTrack = output<SearchTrackItemRdo>();

    protected onPlayTrack() {
        this.playTrack.emit(this.track());
    }

    protected onDownloadTrack() {
        this._actions.downloadTrack(this.track());
    }

    protected onDownloadDirect() {
        this._actions.downloadDirect(this.track());
    }

    protected onDeleteTrack() {
        this._actions.delete([this.track().id]);
    }

    protected onOpenDetails() {
        this._details.open(this.track());
    }
}
