import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchSortOption } from '@app/pages/search-view/models/search-sort-option.enum';
import { SearchSettingsModel } from '@app/pages/search-view/models/search-settings-model.type';

export const DEFAULT_SEARCH_SETTINGS: SearchSettingsModel = {
    kind: SearchContentKind.Tracks,
    provider: SearchProvider.SoundCloud,
    duration: SearchDurationFilter.Any,
    sort: SearchSortOption.Relevance,
};
