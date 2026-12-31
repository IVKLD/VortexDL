import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';

export interface SearchSettingsModel {
    kind: SearchContentKind;
    provider: SearchProvider;
    duration: SearchDurationFilter;
    sort: SearchSortOption;
}
