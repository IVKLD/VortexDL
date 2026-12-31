import { Component, effect, input, output, signal } from '@angular/core';
import { NgOptimizedImage } from '@angular/common';
import { MatIcon } from '@angular/material/icon';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { artworkSrcset } from '@shared/utils/artwork-srcset.util';

@Component({
    selector: 'app-player-info',
    imports: [
        MatIcon,
        NgOptimizedImage
    ],
    templateUrl: './player-info.component.html',
    styleUrl: './player-info.component.scss',
})
export class PlayerInfoComponent {
    public readonly track = input.required<PlayableTrack>();
    public readonly loading = input(false);

    private imageKey = '';

    protected readonly imageLoaded = signal(false);
    protected readonly imageFailed = signal(false);
    protected readonly artworkSrcset = artworkSrcset;

    public readonly openDetails = output<PlayableTrack>();

    constructor() {
        effect(() => {
            const track = this.track();
            const key = `${track.id}|${track.artworkUrl ?? ''}`;

            if (key === this.imageKey) {
                return;
            }

            this.imageKey = key;
            this.imageLoaded.set(false);
            this.imageFailed.set(false);
        });
    }

    protected onImageLoad() {
        this.imageLoaded.set(true);
    }

    protected onImageError() {
        this.imageFailed.set(true);
    }
}
