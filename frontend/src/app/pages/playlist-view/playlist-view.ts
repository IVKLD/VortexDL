import { Component, DestroyRef, inject } from '@angular/core';
import { ActivatedRoute, Router } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { distinctUntilChanged, map } from 'rxjs';
import { LastPlaylistService } from '@app/services/last-playlist.service';
import { PlaylistSummary } from '@app/pages/search-view/models/playlist-summary.type';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { PlaylistDetailsComponent } from './components/playlist-details/playlist-details.component';
import { PlaylistNavigationState } from './models/playlist-navigation-state.type';
import { PlaylistViewState } from './playlist-view.state';

@Component({
    selector: 'app-playlist-view',
    imports: [
        PlaylistDetailsComponent,
        EmptyPaneComponent,
    ],
    providers: [PlaylistViewState],
    templateUrl: './playlist-view.html',
    styleUrl: './playlist-view.scss',
})
export class PlaylistView {
    private readonly _destroyRef = inject(DestroyRef);
    private readonly _route = inject(ActivatedRoute);
    private readonly _router = inject(Router);
    private readonly _lastPlaylist = inject(LastPlaylistService);
    protected readonly state = inject(PlaylistViewState);

    constructor() {
        this._route.queryParamMap.pipe(
            map((params) => params.get('url') ?? ''),
            distinctUntilChanged(),
            takeUntilDestroyed(this._destroyRef),
        ).subscribe((url) => {
            const preview = this.previewFor(url);
            this.state.load(url, preview);
            const normalizedUrl = this.state.url();
            if (normalizedUrl) this._lastPlaylist.remember(normalizedUrl, preview);
        });
    }

    private previewFor(url: string): PlaylistSummary | null {
        if (!url) return null;
        const extrasState = this._router.currentNavigation()?.extras.state as PlaylistNavigationState | undefined;
        const preview = extrasState?.preview;
        if (preview?.permalinkUrl === url) return preview;
        const lastPlaylist = this._lastPlaylist.lastPlaylist();
        if (lastPlaylist?.summary?.permalinkUrl === url) return lastPlaylist.summary;
        return null;
    }
}
