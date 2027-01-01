import { Component, computed, input } from '@angular/core';
import { NgOptimizedImage } from '@angular/common';
import { DurationPipe } from '@shared/pipes/duration.pipe';
import { PlatformChipComponent } from '@shared/components/platform-chip/platform-chip.component';
import { PlatformPipe } from '@shared/pipes/platform.pipe';
import { PlaylistDetails } from '@shared/models/playlist-details.type';

@Component({
    selector: 'app-playlist-details',
    imports: [
        NgOptimizedImage,
        PlatformChipComponent,
        DurationPipe,
        PlatformPipe,
    ],
    templateUrl: './playlist-details.component.html',
    styleUrl: './playlist-details.component.scss',
})
export class PlaylistDetailsComponent {
    public readonly data = input<PlaylistDetails | null>(null);
    public readonly loading = input(false);

    protected readonly totalDurationMs = computed(() => {
        const playlist = this.data();
        if (!playlist) return 0;
        const total = playlist.tracks.reduce((sum, track) => sum + (track.duration ?? 0), 0);
        return total > 0 ? total : (playlist.durationMs ?? 0);
    });
}
