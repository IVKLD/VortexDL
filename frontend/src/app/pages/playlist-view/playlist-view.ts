import { Component, inject } from '@angular/core';
import { ActivatedRoute, Router } from '@angular/router';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { distinctUntilChanged } from 'rxjs';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatTooltip } from '@angular/material/tooltip';
import {
    FixedSizeVirtualScrollStrategy,
    RxVirtualFor,
    RxVirtualScrollViewportComponent,
    RxVirtualScrollWindowDirective,
} from '@rx-angular/template/virtual-scrolling';
import { LastPlaylistService } from '@app/services/playlist/last-playlist.service';
import { PlayerService } from '@app/services/player/player.service';
import { SEARCH_ROW_HEIGHT } from '@app/pages/search-view/constants/search-row-height.constant';
import { EmptyPaneComponent } from '@shared/components/empty-pane/empty-pane';
import { SearchTrackItemRdo } from '@shared/models/search-track-item-rdo.type';
import { SearchResultItemComponent } from '../search-view/components/search-result-item/search-result-item';
import { SearchSkeletonComponent } from '../search-view/components/search-skeleton/search-skeleton';
import { PlaylistDetailsComponent } from './components/playlist-details/playlist-details.component';
import { PlaylistViewState } from './playlist-view.state';
import { isSupportedPlatform } from './utils/is-supported-platform.util';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-playlist-view',
    imports: [
        PlaylistDetailsComponent,
        EmptyPaneComponent,
        RxVirtualScrollViewportComponent,
        RxVirtualFor,
        FixedSizeVirtualScrollStrategy,
        RxVirtualScrollWindowDirective,
        SearchResultItemComponent,
        SearchSkeletonComponent,
        MatIcon,
        MatIconButton,
        MatTooltip,
    ],
    providers: [PlaylistViewState],
    templateUrl: './playlist-view.html',
    styleUrl: './playlist-view.scss',
})
export class PlaylistView {
    private readonly _route = inject(ActivatedRoute);
    private readonly _router = inject(Router);
    private readonly _player = inject(PlayerService);
    private readonly _lastPlaylist = inject(LastPlaylistService);
    protected readonly state = inject(PlaylistViewState);
    protected readonly itemSize = SEARCH_ROW_HEIGHT;

    constructor() {
        this._route.queryParamMap
            .pipe(
                distinctUntilChanged((a, b) =>
                    a.get('url') === b.get('url') &&
                    a.get('platform') === b.get('platform') &&
                    a.get('id') === b.get('id')
                ),
                takeUntilDestroyed(),
            )
            .subscribe({
                next: (params) => {
                    const url = params.get('url');
                    if (url) return this.state.loadByUrl(url);

                    const platform = params.get('platform');
                    const id = params.get('id');

                    if (id && isSupportedPlatform(platform)) {
                        return this.state.loadById(platform, id);
                    }

                    this.state.clear();
                },
                error: logError('Failed to load playlist params'),
            });
    }

    protected onPlayTrack(track: SearchTrackItemRdo) {
        const playlist = this.state.playlist();
        if (!playlist) return;
        if (!this._player.playPlaylist(playlist, this.state.tracks(), track)) return;
        this._lastPlaylist.save(playlist);
    }

    protected back() {
        this._router.navigate(['/search']);
    }
}
