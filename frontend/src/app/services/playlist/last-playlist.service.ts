import { Injectable, signal } from '@angular/core';
import { PlaylistSummary } from '@shared/models/playlist-summary.type';
import { LastPlaylist } from '@shared/models/last-playlist.type';
import { clearLastPlaylist } from '@app/services/playlist/utils/clear-last-playlist.util';
import { loadLastPlaylist } from '@app/services/playlist/utils/load-last-playlist.util';
import { saveLastPlaylist } from '@app/services/playlist/utils/save-last-playlist.util';

@Injectable({ providedIn: 'root' })
export class LastPlaylistService {
    private readonly _lastPlaylist = signal<LastPlaylist | null>(loadLastPlaylist());

    public readonly lastPlaylist = this._lastPlaylist.asReadonly();

    public save(summary: PlaylistSummary) {
        const next: LastPlaylist = { url: summary.permalinkUrl, summary };
        this._lastPlaylist.set(next);
        saveLastPlaylist(next);
    }

    public clear() {
        this._lastPlaylist.set(null);
        clearLastPlaylist();
    }
}
