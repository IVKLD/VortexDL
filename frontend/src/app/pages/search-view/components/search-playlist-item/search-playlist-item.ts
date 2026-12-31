import { Component, computed, input, output } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatMenuModule } from '@angular/material/menu';
import { MusicCard } from '@shared/components/music-card/music-card';
import { MusicCardTrack } from '@shared/components/music-card/models/music-card-track.type';
import { DurationPipe } from '@shared/pipes/duration.pipe';
import { PlatformChipComponent } from '@shared/components/platform-chip/platform-chip.component';
import { PlatformPipe } from '@shared/pipes/platform.pipe';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';

@Component({
    selector: 'app-search-playlist-item',
    imports: [
        MusicCard,
        MatIcon,
        MatIconButton,
        MatMenuModule,
        DurationPipe,
        PlatformChipComponent,
        PlatformPipe,
    ],
    templateUrl: './search-playlist-item.html',
    styleUrl: './search-playlist-item.scss',
})
export class SearchPlaylistItemComponent {
    public readonly playlist = input.required<PlaylistSummary>();
    public readonly isActive = input<boolean>(false);

    protected readonly card = computed<MusicCardTrack>(() => {
        const playlist = this.playlist();
        return {
            id: playlist.id,
            title: playlist.title,
            artist: playlist.author,
            artworkUrl: playlist.artworkUrl ?? undefined,
        };
    });

    public readonly openPlaylist = output<PlaylistSummary>();
}
