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
import { trackRestrictionTooltip } from '@shared/utils/track-restriction-tooltip.util';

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
    private readonly restrictions = inject(TrackRestrictionService);

    readonly track = input.required<SearchTrackItemRdo>();
    readonly isPlaying = input<boolean>(false);
    readonly isLoadingStream = input<boolean>(false);
    readonly isDownloaded = input<boolean>(false);
    readonly isDownloading = input<boolean>(false);

    protected readonly restriction = computed(() => this.restrictions.resolve(this.track()));
    protected readonly isRestricted = computed(() => this.restriction() !== null);
    protected readonly restrictionTooltip = computed(() => {
        const restriction = this.restriction();
        return restriction ? trackRestrictionTooltip(restriction) : '';
    });

    readonly playTrack = output<SearchTrackItemRdo>();
    readonly downloadTrack = output<SearchTrackItemRdo>();
    readonly downloadDirect = output<SearchTrackItemRdo>();
    readonly deleteTrack = output<SearchTrackItemRdo>();
    readonly openDetails = output<SearchTrackItemRdo>();

    protected onPlayTrack(): void {
        if (this.isRestricted()) return;
        this.playTrack.emit(this.track());
    }
}
