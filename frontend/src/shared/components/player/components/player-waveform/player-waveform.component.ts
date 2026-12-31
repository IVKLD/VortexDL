import { Component, computed, effect, inject, OnDestroy, signal } from '@angular/core';
import { Subscription } from 'rxjs';
import { PlayerService } from '@app/services/player.service';
import { PlayerWaveformService } from '@app/services/player/waveform.service';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { WaveformRect } from './models/waveform-rect.type';
import { buildWaveformBars } from './utils/build-waveform-bars.util';
import { isSoundCloudTrack } from './utils/is-soundcloud-track.util';

@Component({
    selector: 'app-player-waveform',
    templateUrl: './player-waveform.component.html',
    styleUrl: './player-waveform.component.scss',
})
export class PlayerWaveformComponent implements OnDestroy {
    private readonly waveformService = inject(PlayerWaveformService);
    protected readonly player = inject(PlayerService);

    private waveformSub?: Subscription;
    private draggingPointerId: number | null = null;
    private requestedTrackId: number | null = null;
    private readonly draggingRatio = signal<number | null>(null);
    private readonly settledTrackId = signal<number | null>(null);

    protected readonly skeletonBars = Array.from({ length: 32 }, (_, index) => index);
    protected readonly bars = signal<WaveformRect[]>([]);
    protected readonly isSoundCloud = computed(() => {
        const track = this.player.currentTrack();
        return !!track && isSoundCloudTrack(track);
    });
    protected readonly loading = computed(() =>
        this.isSoundCloud() && this.settledTrackId() !== this.player.currentTrack()?.id
    );
    protected readonly showWaveform = computed(() =>
        this.isSoundCloud() && this.bars().length > 0
    );
    protected readonly ratio = computed(() => {
        const dragging = this.draggingRatio();

        if (dragging !== null) {
            return dragging;
        }

        const duration = this.player.duration();

        if (duration <= 0) {
            return 0;
        }

        return Math.max(0, Math.min(1, this.player.progress() / duration));
    });
    protected readonly clipPath = computed(() => `inset(0 ${(1 - this.ratio()) * 100}% 0 0)`);
    protected readonly ariaValue = computed(() => Math.round(this.ratio() * 100));

    constructor() {
        effect(() => {
            this.loadWaveform(this.player.currentTrack());
        });
    }

    private resetWaveform(requestedTrackId: number | null): void {
        this.waveformSub?.unsubscribe();
        this.waveformSub = undefined;
        this.requestedTrackId = requestedTrackId;
        this.draggingPointerId = null;
        this.draggingRatio.set(null);
        this.settledTrackId.set(null);
        this.bars.set([]);
    }

    private loadWaveform(track: PlayableTrack | null): void {
        if (!track || !isSoundCloudTrack(track)) {
            this.resetWaveform(null);
            return;
        }

        if (track.id === this.requestedTrackId) {
            return;
        }

        this.resetWaveform(track.id);
        const trackId = track.id;
        this.waveformSub = this.waveformService.get(trackId).subscribe({
            next: (samples) => {
                this.bars.set(buildWaveformBars(samples));
                this.settledTrackId.set(trackId);
            },
            error: () => {
                this.bars.set([]);
                this.settledTrackId.set(trackId);
            },
        });
    }

    private ratioFromEvent(event: PointerEvent, element: HTMLElement): number {
        const rect = element.getBoundingClientRect();

        if (rect.width <= 0) {
            return 0;
        }

        return Math.max(0, Math.min(1, (event.clientX - rect.left) / rect.width));
    }

    private seekRatio(ratio: number): void {
        const duration = this.player.seekDuration();

        if (duration > 0) {
            this.player.seek(ratio * duration);
        }
    }

    protected onPointerDown(event: PointerEvent): void {
        if (this.loading() || this.player.loadingTrackId() !== null || (event.pointerType === 'mouse' && event.button !== 0)) {
            return;
        }

        const element = event.currentTarget as HTMLElement | null;

        if (!element || this.player.seekDuration() <= 0) {
            return;
        }

        element.setPointerCapture(event.pointerId);
        this.draggingPointerId = event.pointerId;
        this.draggingRatio.set(this.ratioFromEvent(event, element));
        event.preventDefault();
    }

    protected onPointerMove(event: PointerEvent): void {
        if (event.pointerId !== this.draggingPointerId) {
            return;
        }

        const element = event.currentTarget as HTMLElement | null;

        if (!element) {
            return;
        }

        this.draggingRatio.set(this.ratioFromEvent(event, element));
    }

    protected onPointerUp(event: PointerEvent): void {
        if (event.pointerId !== this.draggingPointerId) {
            return;
        }

        const element = event.currentTarget as HTMLElement | null;
        const ratio = element ? this.ratioFromEvent(event, element) : this.ratio();

        if (element && element.hasPointerCapture(event.pointerId)) {
            element.releasePointerCapture(event.pointerId);
        }

        this.draggingPointerId = null;
        this.draggingRatio.set(null);
        this.seekRatio(ratio);
    }

    protected onPointerCancel(event: PointerEvent): void {
        if (event.pointerId !== this.draggingPointerId) {
            return;
        }

        const element = event.currentTarget as HTMLElement | null;

        if (element && element.hasPointerCapture(event.pointerId)) {
            element.releasePointerCapture(event.pointerId);
        }

        this.draggingPointerId = null;
        this.draggingRatio.set(null);
    }

    protected onKeyDown(event: KeyboardEvent): void {
        if (this.loading() || this.player.loadingTrackId() !== null || (event.key !== 'ArrowLeft' && event.key !== 'ArrowRight')) {
            return;
        }

        const duration = this.player.seekDuration();

        if (duration <= 0) {
            return;
        }

        const delta = event.key === 'ArrowRight' ? 5 : -5;
        this.player.seek(Math.max(0, Math.min(duration, this.player.progress() + delta)));
        event.preventDefault();
    }

    public ngOnDestroy(): void {
        this.waveformSub?.unsubscribe();
    }
}
