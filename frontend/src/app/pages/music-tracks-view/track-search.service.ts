import { computed, Injectable, signal } from '@angular/core';
import { debounce, form } from '@angular/forms/signals';
import { MusicTrack } from '@shared/models/music-track.type';
import Fuse from 'fuse.js';

@Injectable({ providedIn: 'root' })
export class TrackSearch {
    private readonly _fuseCache = new WeakMap<MusicTrack[], Fuse<MusicTrack>>();

    public readonly query = signal<string>('');

    public readonly form = form(this.query, (p) => {
        debounce(p, 200);
    });

    public readonly isSearching = computed(() => this.form().value() !== this.query());
    public readonly isEmpty = computed(() => this.query().trim().length === 0);
    public readonly hasQuery = computed(() => !this.isEmpty());

    private getFuse(tracks: MusicTrack[]): Fuse<MusicTrack> {
        let fuse = this._fuseCache.get(tracks);

        if (!fuse) {
            fuse = new Fuse(tracks, {
                keys: [
                    { name: 'title', weight: 1 },
                    { name: 'artist', weight: 0.7 },
                ],
                threshold: 0.3,
                distance: 100,
                ignoreLocation: true,
            });
            this._fuseCache.set(tracks, fuse);
        }

        return fuse;
    }

    public filter(tracks: MusicTrack[]): MusicTrack[] {
        const q = this.query().trim();

        if (!q) {
            return tracks;
        }

        return this.getFuse(tracks).search(q).map((r) => r.item);
    }

}
