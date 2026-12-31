import { effect, inject, Injectable, NgZone, signal } from '@angular/core';
import { DURATION_SETTLE_MS } from '@app/services/utils/duration-settle-ms.util';

@Injectable({
    providedIn: 'root'
})
export class AudioEngineService {
    private readonly zone = inject(NgZone);
    private readonly _audio = new Audio();
    private pendingSeek: number | null = null;
    private durationTimer?: ReturnType<typeof setTimeout>;
    private pendingDuration: number | null = null;

    private readonly _volume = signal<number>(
        +(localStorage.getItem('player_volume') ?? 0.2)
    );

    public readonly isPlaying = signal(false);
    public readonly progress = signal(0);
    public readonly duration = signal(0);
    public readonly volume = this._volume.asReadonly();

    public onEnded?: () => void;
    public onError?: (err: MediaError | null) => void;

    constructor() {
        this.listenToAudioEvents();

        effect(() => {
            const vol = this.volume();
            this._audio.volume = Math.pow(vol, 2);
            localStorage.setItem('player_volume', vol.toString());
        });
    }

    private applyPendingSeek(duration: number): void {
        if (this.pendingSeek === null) {
            return;
        }

        const target = Math.min(this.pendingSeek, duration);
        this.pendingSeek = null;
        this._audio.currentTime = target;
        this.progress.set(target);
    }

    private clearDurationTimer(): void {
        if (this.durationTimer !== undefined) {
            clearTimeout(this.durationTimer);
            this.durationTimer = undefined;
        }

        this.pendingDuration = null;
    }

    private syncDuration(): void {
        const raw = this._audio.duration;
        const validDuration = Number.isFinite(raw) && raw > 0 ? raw : 0;

        if (validDuration <= 0) {
            return;
        }

        this.applyPendingSeek(validDuration);

        if (validDuration === this.duration()) {
            this.clearDurationTimer();
            return;
        }

        if (this.durationTimer !== undefined && this.pendingDuration === validDuration) {
            return;
        }

        this.clearDurationTimer();
        this.pendingDuration = validDuration;
        this.durationTimer = setTimeout(() => {
            this.durationTimer = undefined;

            if (this.pendingDuration !== validDuration) {
                return;
            }

            this.pendingDuration = null;
            this.duration.set(validDuration);
        }, DURATION_SETTLE_MS);
    }

    private listenToAudioEvents(): void {
        this.zone.runOutsideAngular(() => {
            this._audio.addEventListener('timeupdate', () => {
                if (this.pendingSeek !== null) {
                    return;
                }

                this.progress.set(this._audio.currentTime);
            });

            this._audio.addEventListener('loadedmetadata', () => this.syncDuration());
            this._audio.addEventListener('durationchange', () => this.syncDuration());

            this._audio.addEventListener('play', () => {
                this.isPlaying.set(true);
            });

            this._audio.addEventListener('pause', () => {
                this.isPlaying.set(false);
            });

            this._audio.addEventListener('ended', () => {
                this.zone.run(() => this.onEnded?.());
            });
            this._audio.addEventListener('error', () => {
                const mediaError = this._audio.error;
                this.zone.run(() => this.onError?.(mediaError));
            });
        });
    }

    public get audio(): HTMLAudioElement {
        return this._audio;
    }

    public setVolume(value: number): void {
        this._volume.set(value);
    }

    public toggleMute(): void {
        if (this._volume() > 0) {
            this._volume.set(0);
        } else {
            this._volume.set(0.2);
        }
    }

    public seek(time: number): void {
        if (!Number.isFinite(time) || time < 0) {
            return;
        }

        const max = this._audio.duration;
        const metadataReady = this._audio.readyState >= 1 && Number.isFinite(max) && max > 0;

        if (!metadataReady) {
            this.pendingSeek = time;
            this.progress.set(time);
            return;
        }

        const target = Math.min(time, max);
        this.pendingSeek = null;
        this._audio.currentTime = target;
        this.progress.set(target);
    }

    public pause(): void {
        this._audio.pause();
    }

    public stop(): void {
        this.pendingSeek = null;
        this.clearDurationTimer();
        this._audio.pause();
        this._audio.removeAttribute('src');
        this._audio.load();
        this.isPlaying.set(false);
        this.progress.set(0);
        this.duration.set(0);
    }

    public async playSource(src: string): Promise<void> {
        this.pendingSeek = null;
        this.clearDurationTimer();
        this.progress.set(0);
        this.duration.set(0);
        this._audio.src = src;
        this._audio.load();
        await this._audio.play();
    }
}
