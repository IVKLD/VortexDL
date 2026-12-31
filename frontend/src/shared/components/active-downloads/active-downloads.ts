import {Component, input, output} from '@angular/core';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
} from '@rx-angular/template/virtual-scrolling';
import { DownloadItem } from '@app/services/models/download-item.type';
import {ActiveDownloadItemComponent} from './components/active-download-item/active-download-item.component';

@Component({
    selector: 'app-active-downloads',
    templateUrl: './active-downloads.html',
    styleUrls: ['./active-downloads.scss'],
    host: {
        '[style.display]': 'items().length > 0 ? "flex" : "none"',
    },
    imports: [
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollViewportComponent,
        ActiveDownloadItemComponent,
    ],
    })
export class ActiveDownloadsComponent {
    public readonly items = input.required<DownloadItem[]>();
    public readonly remove = output<number>();
}
