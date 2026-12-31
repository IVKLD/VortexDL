import { Injectable, signal } from '@angular/core';
import { HeaderConfig } from '@shared/components/bricks/header/models/header-config.type';
import { HeaderFeature } from '@shared/components/bricks/header/models/header-feature.enum';
import { HeaderSearchBind } from '@shared/components/bricks/header/models/header-search-bind.type';
import { HeaderSortBind } from '@shared/components/bricks/header/models/header-sort-bind.type';

@Injectable({
    providedIn: 'root'
})
export class HeaderService {
    public readonly config = signal<HeaderConfig | undefined>(undefined);
    public readonly searchBind = signal<HeaderSearchBind | null>(null);
    public readonly sortBind = signal<HeaderSortBind<unknown> | null>(null);

    public hasFeature(feature: HeaderFeature): boolean {
        return this.config()?.features.includes(feature) ?? false;
    }
}
