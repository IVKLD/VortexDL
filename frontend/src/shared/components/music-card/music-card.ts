import { booleanAttribute, Component, computed, input, output } from '@angular/core';
import { NgOptimizedImage } from '@angular/common';
import { MatIcon } from '@angular/material/icon';
import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { MatTooltip } from '@angular/material/tooltip';
import { MusicCardTrack } from '@shared/components/music-card/models/music-card-track.type';
import { artworkSrcset } from '@shared/utils/artwork-srcset.util';

@Component({
    selector: 'app-music-card',
    imports: [NgOptimizedImage, MatIcon, MatProgressSpinner, MatTooltip],
    templateUrl: './music-card.html',
    styleUrl: './music-card.scss',
    host: {
        '[class.active]': 'isActive() || isPlaying()',
        '[class.selected]': 'isSelected()',
        '[class.restricted]': 'playDisabled()',
        '[attr.tabindex]': 'playDisabled() ? -1 : 0',
        'role': 'button'
    }
})
export class MusicCard {
    public readonly track = input.required<MusicCardTrack>();
    public readonly isActive = input<boolean>(false);
    public readonly isPlaying = input<boolean>(false);
    public readonly isSelected = input<boolean>(false);
    public readonly isLoadingStream = input<boolean>(false);
    public readonly showPlayOverlay = input(true, { transform: booleanAttribute });
    public readonly playDisabled = input(false, { transform: booleanAttribute });
    public readonly playDisabledTooltip = input<string>('');
    protected readonly artworkSrcset = artworkSrcset;

    protected readonly playIcon = computed(() => {
        if (this.playDisabled()) return 'block';
        return this.isPlaying() ? 'pause' : 'play_arrow';
    });

    public readonly playTrack = output<MusicCardTrack>();

    protected onPlayClick(event: MouseEvent) {
        event.stopPropagation();
        if (this.playDisabled()) return;
        this.playTrack.emit(this.track());
    }
}
