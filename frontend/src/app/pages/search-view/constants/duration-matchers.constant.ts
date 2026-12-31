import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';

export const DURATION_MATCHERS: Record<
    Exclude<SearchDurationFilter, SearchDurationFilter.Any>,
    (seconds: number) => boolean
> = {
    [SearchDurationFilter.Short]: (seconds) => seconds < 120,
    [SearchDurationFilter.Medium]: (seconds) => seconds >= 120 && seconds <= 600,
    [SearchDurationFilter.Long]: (seconds) => seconds > 600 && seconds <= 1800,
    [SearchDurationFilter.Epic]: (seconds) => seconds > 1800,
};
