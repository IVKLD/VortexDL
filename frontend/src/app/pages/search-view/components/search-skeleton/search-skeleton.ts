import { Component, DestroyRef, OnInit, inject, signal } from '@angular/core';
import { SEARCH_ROW_HEIGHT } from '@app/pages/search-view/constants/search-row-height.constant';

@Component({
    selector: 'app-search-skeleton',
    imports: [],
    templateUrl: './search-skeleton.html',
    styleUrl: './search-skeleton.scss',
    host: {
        '(window:resize)': 'onResize()'
    }
})
export class SearchSkeletonComponent implements OnInit {
    private readonly _destroyRef = inject(DestroyRef);
    private _frameId: number | null = null;

    protected readonly skeletons = signal<number[]>([]);

    private _scheduleUpdate() {
        if (this._frameId !== null) {
            return;
        }

        this._frameId = requestAnimationFrame(() => {
            this._frameId = null;
            this._updateCount();
        });
    }

    private _updateCount() {
        const height = window.innerHeight;
        const count = Math.max(5, Math.ceil(height / SEARCH_ROW_HEIGHT) + 1);

        if (this.skeletons().length !== count) {
            this.skeletons.set(Array.from({ length: count }, (_, i) => i));
        }
    }

    protected onResize() {
        this._scheduleUpdate();
    }

    public ngOnInit() {
        this._destroyRef.onDestroy(() => {
            if (this._frameId !== null) {
                cancelAnimationFrame(this._frameId);
                this._frameId = null;
            }
        });
        this._scheduleUpdate();
    }
}
