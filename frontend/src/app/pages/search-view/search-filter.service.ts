import { Injectable } from '@angular/core';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { SearchDurationFilter } from '@app/pages/search-view/models/search-duration-filter.enum';
import { DURATION_MATCHERS } from '@app/pages/search-view/constants/duration-matchers.constant';

@Injectable({ providedIn: 'root' })
export class SearchFilterService {
    private matchesDuration(
        durationMs: number | null,
        filter: Exclude<SearchDurationFilter, SearchDurationFilter.Any>
    ): boolean {
        if (durationMs == null) return false;
        return DURATION_MATCHERS[filter](durationMs / 1000);
    }

    public filterByDuration(
        tracks: SearchTrackItemRdo[],
        duration: SearchDurationFilter
    ): SearchTrackItemRdo[] {
        if (duration === SearchDurationFilter.Any) {
            return tracks;
        }

        return tracks.filter((t) => this.matchesDuration(t.duration, duration));
    }
}
