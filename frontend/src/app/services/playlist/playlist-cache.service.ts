import { Injectable } from '@angular/core';
import { PlaylistDetails } from '@shared/models/playlist-details.type';
import { PLAYLIST_CACHE_STORAGE_PREFIX } from './constants/playlist-cache-storage-prefix.constant';

@Injectable({ providedIn: 'root' })
export class PlaylistCacheService {
    private readonly _items = new Map<string, PlaylistDetails>();

    private remove(storageKey: string): void {
        try {
            sessionStorage.removeItem(storageKey);
        } catch {
            // ignore storage access errors
        }
    }

    public get(key: string): PlaylistDetails | undefined {
        const inMemory = this._items.get(key);
        if (inMemory) return inMemory;

        const storageKey = `${PLAYLIST_CACHE_STORAGE_PREFIX}${key}`;
        let raw: string | null;

        try {
            raw = sessionStorage.getItem(storageKey);
        } catch {
            return undefined;
        }

        if (!raw) return undefined;

        let parsed: unknown;

        try {
            parsed = JSON.parse(raw);
        } catch {
            this.remove(storageKey);
            return undefined;
        }

        if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) {
            this.remove(storageKey);
            return undefined;
        }

        const details = parsed as PlaylistDetails;
        this._items.set(key, details);
        return details;
    }

    public set(key: string, details: PlaylistDetails): void {
        this._items.set(key, details);

        try {
            sessionStorage.setItem(`${PLAYLIST_CACHE_STORAGE_PREFIX}${key}`, JSON.stringify(details));
        } catch {
            // quota or storage access errors are non-critical for the cache
        }
    }
}
