import {Component, input, output} from '@angular/core';
import { DownloadItem } from '@app/services/models/download-item.type';
import { DownloadStatus } from '@app/services/models/download-status.enum';
import {MatIcon} from '@angular/material/icon';
import {MatProgressBar} from '@angular/material/progress-bar';
import {NgOptimizedImage} from '@angular/common';
import {MatIconButton} from "@angular/material/button";
import { artworkSrcset } from '@shared/utils/artwork-srcset.util';

@Component({
    selector: 'app-active-download-item',
    imports: [MatIcon, MatProgressBar, NgOptimizedImage, MatIconButton],
    templateUrl: './active-download-item.component.html',
    styleUrl: './active-download-item.component.scss',
    host: {
        '[class.failed]': 'item().status === DownloadStatus.Failed',
        '[style.--progress-width.%]': 'progressPercent',
    },
})
export class ActiveDownloadItemComponent {
    public readonly item = input.required<DownloadItem>();
    protected readonly DownloadStatus = DownloadStatus;
    protected readonly artworkSrcset = artworkSrcset;
    public readonly remove = output<number>();

    protected get hasProgress(): boolean {
        return (this.item().progress ?? 0) > 0;
    }

    protected get progressPercent(): number {
        return Math.round(this.item().progress ?? 0);
    }

}

