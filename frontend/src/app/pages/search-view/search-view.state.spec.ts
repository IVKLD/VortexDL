import { signal } from '@angular/core';
import { TestBed } from '@angular/core/testing';
import { Subject, of } from 'rxjs';
import { LoadingService } from '@app/services/loading.service';
import { NotificationService } from '@app/services/notification.service';
import { PlayerService } from '@app/services/player.service';
import { SettingsState } from '@app/pages/settings-view/settings.state';
import { PlaylistDetails } from '@app/pages/search-view/models/playlist-details.type';
import { SearchContentKind } from '@app/pages/search-view/models/search-content-kind.enum';
import { SearchProvider } from '@app/pages/search-view/models/search-provider.enum';
import { SearchFilterService } from './search-filter.service';
import { SearchHistoryService } from './search-history.service';
import { SearchViewService } from './search-view.service';
import { SearchViewState } from './search-view.state';

const details: PlaylistDetails = {
    id: 'playlist-1',
    title: 'Chill Mix',
    author: 'Artist',
    artworkUrl: null,
    trackCount: 1,
    durationMs: 180_000,
    permalinkUrl: 'https://soundcloud.com/artist/sets/chill-mix',
    tracks: [
        {
            id: 1,
            artist: 'Artist',
            title: 'Track',
            permalinkUrl: 'https://soundcloud.com/artist/track',
            duration: 180_000,
            playbackCount: null,
            genre: null,
        },
    ],
};

const track = (id: number) => ({
    id,
    artist: 'Artist',
    title: `Track ${id}`,
    permalinkUrl: `https://soundcloud.com/artist/${id}`,
    duration: 180_000,
    playbackCount: null,
    genre: null,
});

type Track = ReturnType<typeof track>;

describe('SearchViewState', () => {
    let state: SearchViewState;
    let resolvePlaylist: ReturnType<typeof vi.fn>;
    let searchTracks: ReturnType<typeof vi.fn>;
    let searchPlaylists: ReturnType<typeof vi.fn>;
    let playPlaylist: ReturnType<typeof vi.fn>;

    beforeEach(() => {
        resolvePlaylist = vi.fn().mockReturnValue(of(details));
        searchTracks = vi.fn().mockReturnValue(of({ tracks: [], hasMore: false }));
        searchPlaylists = vi.fn().mockReturnValue(of({ playlists: [], hasMore: false }));
        playPlaylist = vi.fn();
        TestBed.configureTestingModule({
            providers: [
                { provide: SearchViewService, useValue: { resolvePlaylist, searchTracks, searchPlaylists } },
                { provide: SearchFilterService, useValue: { apply: vi.fn((tracks: unknown[]) => tracks) } },
                { provide: SearchHistoryService, useValue: { add: vi.fn() } },
                { provide: NotificationService, useValue: { error: vi.fn(), info: vi.fn(), success: vi.fn() } },
                { provide: SettingsState, useValue: { settingsModel: signal({}) } },
                { provide: PlayerService, useValue: { playPlaylist } },
                { provide: LoadingService, useValue: { isLoading: signal(false) } },
            ],
        });
        state = TestBed.inject(SearchViewState);
    });

    afterEach(() => TestBed.resetTestingModule());

    it('opens a playlist without starting playback', () => {
        state.openPlaylist(details.permalinkUrl, details);
        expect(state.selectedPlaylist()).toEqual(details);
        expect(playPlaylist).not.toHaveBeenCalled();
    });

    it('shows a loading preview without a Loading playlist text label', () => {
        const pending = new Subject<PlaylistDetails>();
        resolvePlaylist.mockReturnValueOnce(pending);
        state.openPlaylist(details.permalinkUrl);
        expect(state.playlistPreview()?.title).toBe('');
        expect(playPlaylist).not.toHaveBeenCalled();

        pending.next(details);
        pending.complete();
        expect(state.selectedPlaylist()).toEqual(details);
        expect(playPlaylist).not.toHaveBeenCalled();
    });

    it('closes the open playlist when a new search starts and ignores stale playlist resolves', () => {
        const pending = new Subject<PlaylistDetails>();
        resolvePlaylist.mockReturnValueOnce(pending);
        state.openPlaylist(details.permalinkUrl);
        state.search('new query');
        expect(state.selectedPlaylist()).toBeNull();
        expect(searchTracks).toHaveBeenCalledOnce();

        pending.next(details);
        pending.complete();
        expect(state.selectedPlaylist()).toBeNull();
        expect(state.playlistPreview()).toBeNull();
    });

    it('ignores stale search responses after a newer search or clear', () => {
        const first = new Subject<{ tracks: Track[]; hasMore: boolean }>();
        const second = new Subject<{ tracks: Track[]; hasMore: boolean }>();
        searchTracks.mockReturnValueOnce(first).mockReturnValueOnce(second);

        state.search('first');
        state.search('second');
        first.next({ tracks: [track(1)], hasMore: true });
        first.complete();
        expect(state.rawTracks()).toEqual([]);

        state.clear();
        second.next({ tracks: [track(2)], hasMore: false });
        second.complete();
        expect(state.rawTracks()).toEqual([]);
    });

    it('preserves track restriction metadata from search and playlist responses', () => {
        searchTracks.mockReturnValueOnce(of({
            tracks: [{ ...track(1), restriction: 'drm' as const }],
            hasMore: false,
        }));
        state.search('drm');
        expect(state.results()[0]?.restriction).toBe('drm');

        const playlistTrack = { ...details.tracks[0]!, restriction: 'go_plus' as const };
        resolvePlaylist.mockReturnValueOnce(of({ ...details, tracks: [playlistTrack] }));
        state.openPlaylist(details.permalinkUrl);
        expect(state.selectedPlaylist()?.tracks[0]?.restriction).toBe('go_plus');
    });

    it('uses the submitted query for loadMore and filter changes instead of the input draft', () => {
        searchTracks
            .mockReturnValueOnce(of({ tracks: [track(1)], hasMore: true }))
            .mockReturnValueOnce(of({ tracks: [track(2)], hasMore: false }));

        state.search('submitted query');
        state.query.set('edited without submit');
        state.loadMore();
        expect(searchTracks).toHaveBeenLastCalledWith(
            'submitted query', 20, 1, SearchProvider.SoundCloud, undefined,
        );
        expect(state.rawTracks().map((t) => t.id)).toEqual([1, 2]);

        state.setProvider(SearchProvider.YouTube);
        expect(searchTracks).toHaveBeenLastCalledWith(
            'submitted query', 20, 0, SearchProvider.YouTube, 'any',
        );
    });

    it('uses the submitted query for playlist loadMore and deduplicates results', () => {
        const playlist = (id: string) => ({
            id, title: id, author: 'Artist', trackCount: 1,
            permalinkUrl: `https://soundcloud.com/artist/sets/${id}`,
        });
        searchPlaylists
            .mockReturnValueOnce(of({ playlists: [playlist('p1')], hasMore: true }))
            .mockReturnValueOnce(of({ playlists: [playlist('p1'), playlist('p2')], hasMore: false }));

        state.setKind(SearchContentKind.Playlists);
        state.search('playlist query');
        state.query.set('edited without submit');
        state.loadMore();
        expect(searchPlaylists).toHaveBeenLastCalledWith('playlist query', 20, 1);
        expect(state.playlists().map((item) => item.id)).toEqual(['p1', 'p2']);
    });
});
