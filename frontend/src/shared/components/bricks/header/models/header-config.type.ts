import { HeaderFeature } from '@shared/components/bricks/header/models/header-feature.enum';
import { HeaderSortOption } from '@shared/components/bricks/header/models/header-sort-option.type';

export interface HeaderConfig {
    title: string;
    features: HeaderFeature[];
    searchPlaceholder?: string;
    sortOptions?: HeaderSortOption<unknown>[];
}
