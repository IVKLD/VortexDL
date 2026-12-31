import { Component, inject } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatButton } from '@angular/material/button';
import { MatMenu, MatMenuItem, MatMenuTrigger } from '@angular/material/menu';
import { SearchViewState } from '../../search-view.state';
import { DURATION_OPTIONS } from '@app/pages/search-view/utils/duration-options.util';
import { SORT_OPTIONS } from '@app/pages/search-view/utils/sort-options.util';
import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';

@Component({
    selector: 'app-search-toolbar',
    imports: [MatIcon, MatButton, MatMenu, MatMenuItem, MatMenuTrigger],
    templateUrl: './search-toolbar.html',
    styleUrl: './search-toolbar.scss',
})
export class SearchToolbarComponent {
    protected readonly state = inject(SearchViewState);
    protected readonly SearchProvider = SearchProvider;
    protected readonly SearchContentKind = SearchContentKind;
    protected readonly SearchDurationFilter = SearchDurationFilter;
    protected readonly SearchSortOption = SearchSortOption;
    protected readonly durationOptions = DURATION_OPTIONS;
    protected readonly sortOptions = SORT_OPTIONS;
}
