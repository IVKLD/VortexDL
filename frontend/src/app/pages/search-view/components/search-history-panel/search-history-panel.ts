import {Component, inject, output} from '@angular/core';
import {MatIcon} from '@angular/material/icon';
import {MatIconButton} from '@angular/material/button';
import {MatTooltip} from '@angular/material/tooltip';
import {SEARCH_HISTORY} from '../../search-history.token';

@Component({
    selector: 'app-search-history-panel',
    imports: [MatIcon, MatIconButton, MatTooltip],
    templateUrl: './search-history-panel.html',
    styleUrl: './search-history-panel.scss',
    host: {
        '(mousedown)': 'onMouseDown($event)',
    },
})
export class SearchHistoryPanelComponent {
    protected readonly history = inject(SEARCH_HISTORY);
    protected readonly selectItem = output<string>();

    protected onMouseDown(event: MouseEvent) {
        event.preventDefault();
    }
}
