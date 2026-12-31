import { Injectable, inject, signal } from '@angular/core';
import { Router } from '@angular/router';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';

@Injectable()
export class PlaylistViewState {
    private readonly _router = inject(Router);
    private readonly _url = signal<string | null>(null);
    private readonly _preview = signal<PlaylistSummary | null>(null);

    public readonly url = this._url.asReadonly();
    public readonly preview = this._preview.asReadonly();

    private reset() {
        this._url.set(null);
        this._preview.set(null);
    }

    public load(url: string, preview?: PlaylistSummary | null) {
        const normalized = url.trim();

        if (!normalized) {
            this.reset();
            this._router.navigate(['/search']);
            return;
        }

        this._url.set(normalized);
        this._preview.set(preview ?? null);
    }

    public back() {
        this.reset();
        this._router.navigate(['/search']);
    }
}
