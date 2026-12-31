import {Component, computed, effect, ElementRef, inject, input, OnDestroy, Renderer2, viewChild} from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { PlayerService } from '@app/services/player/player.service';
import {MatButton} from "@angular/material/button";

import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { formatDurationSeconds } from '@shared/utils/format-duration-seconds.util';
import { DIAL_CIRCUMFERENCE } from './constants/dial-circumference.constant';
import { dialAriaValue } from './utils/dial-aria-value.util';
import { handleDialKeydown } from './utils/handle-dial-keydown.util';

@Component({
    selector: 'app-player-dial',
    imports: [
        MatIcon,
        MatButton,
        MatProgressSpinner,
    ],
    templateUrl: './player-dial.component.html',
    styleUrl: './player-dial.component.scss',
    host: {
        '[class.loading]': 'isLoading()',
        'tabindex': '0',
        'role': 'slider',
        'aria-valuemin': '0',
        'aria-valuemax': '100',
        '[attr.aria-valuenow]': 'ariaValue()',
        '(keydown)': 'onKeyDown($event)',
        '(pointerdown)': 'onPointerDown($event)',
        '(pointermove)': 'onPointerMove($event)',
        '(pointerup)': 'onPointerUp($event)',
        '(pointercancel)': 'onPointerCancel($event)',
        '(pointerenter)': 'onPointerEnter()',
        '(pointerleave)': 'onPointerLeave()'
    }
})
export class PlayerDialComponent implements OnDestroy {
    private readonly elementRef = inject<ElementRef<HTMLElement>>(ElementRef);
    private readonly renderer = inject(Renderer2);
    protected readonly player = inject(PlayerService);
    public readonly loading = input(false);

    private readonly progressCircle = viewChild.required<ElementRef<SVGCircleElement>>('progressCircle');
    private readonly timerText = viewChild.required<ElementRef<HTMLSpanElement>>('timerText');

    private isDragging = false;
    private isHovered = false;
    private dragProgress = 0;

    private cachedCenterX = 0;
    private cachedCenterY = 0;

    private dragPointerId: number | null = null;
    private dragTarget: HTMLElement | null = null;

    private animationFrameId?: number;
    private lastText = '';

    private runLoop = () => {
        this.updateUI();

        if (this.player.isPlaying() || this.isDragging || this.isHovered) {
            this.animationFrameId = requestAnimationFrame(this.runLoop);
        } else {
            this.animationFrameId = undefined;
        }
    };

    protected readonly playIcon = computed(() =>
        this.player.isPlaying() ? 'pause' : 'play_arrow'
    );
    protected readonly isLoading = computed(() =>
        this.loading() || this.player.loadingTrackId() !== null
    );
    protected readonly circumference = DIAL_CIRCUMFERENCE;
    protected readonly ariaValue = computed(() => dialAriaValue(this.player.progress(), this.player.duration()));
    protected readonly onKeyDown = (event: KeyboardEvent) => handleDialKeydown(this.player, event, this.isLoading());

    constructor() {
        effect(() => {
            this.player.isPlaying();
            this.player.progress();
            this.player.duration();
            this.isLoading();
            this.startLoop();
        });
    }

    private startLoop() {
        if (this.animationFrameId !== undefined) {
            return;
        }

        this.animationFrameId = requestAnimationFrame(this.runLoop);
    }

    private stopLoop() {
        if (this.animationFrameId !== undefined) {
            cancelAnimationFrame(this.animationFrameId);
            this.animationFrameId = undefined;
        }
    }

    private updateUI() {
        if (this.isLoading()) {
            this.renderer.setStyle(
                this.progressCircle().nativeElement,
                'stroke-dashoffset',
                `${DIAL_CIRCUMFERENCE}`
            );

            if (this.isHovered || this.isDragging) {
                this.updateTimerText('--:-- / --:--');
            }

            return;
        }

        const duration = this.player.duration();
        const progress = this.isDragging ? this.dragProgress : this.player.progress();

        const ratio = duration > 0 ? Math.max(0, Math.min(1, progress / duration)) : 0;
        const offset = DIAL_CIRCUMFERENCE * (1 - ratio);

        this.renderer.setStyle(this.progressCircle().nativeElement, 'stroke-dashoffset', `${offset}`);

        if (this.isHovered || this.isDragging) {
            this.updateTimerText(`${formatDurationSeconds(progress)} / ${formatDurationSeconds(duration)}`);
        }
    }

    private updateTimerText(text: string) {
        if (this.lastText !== text) {
            this.lastText = text;
            this.renderer.setProperty(this.timerText().nativeElement, 'innerText', text);
        }
    }

    private startDrag(clientX: number, clientY: number): boolean {
        this.cleanupDrag();

        if (this.isLoading() || this.player.seekDuration() <= 0) {
            return false;
        }

        this.isDragging = true;
        this.startLoop();

        const rect = this.elementRef.nativeElement.getBoundingClientRect();
        this.cachedCenterX = rect.left + rect.width / 2;
        this.cachedCenterY = rect.top + rect.height / 2;

        this.updateDragProgress(clientX, clientY);
        return true;
    }

    private updateDragProgress(clientX: number, clientY: number) {
        const duration = this.player.seekDuration();
        if (duration <= 0) return;

        const dx = clientX - this.cachedCenterX;
        const dy = clientY - this.cachedCenterY;

        let angle = Math.atan2(dy, dx) + Math.PI / 2;

        if (angle < 0) {
            angle += 2 * Math.PI;
        }

        const ratio = angle / (2 * Math.PI);
        this.dragProgress = ratio * duration;
    }

    private endDrag() {
        if (this.isDragging) {
            this.player.seek(this.dragProgress);
        }

        this.cleanupDrag();
    }

    private cleanupDrag() {
        this.isDragging = false;

        if (
            this.dragTarget &&
            this.dragPointerId !== null &&
            this.dragTarget.hasPointerCapture(this.dragPointerId)
        ) {
            this.dragTarget.releasePointerCapture(this.dragPointerId);
        }

        this.dragPointerId = null;
        this.dragTarget = null;
    }

    protected onTogglePlay(event: Event) {
        event.stopPropagation();

        if (this.isLoading()) {
            return;
        }

        this.player.togglePlay();
    }

    protected onPointerEnter() {
        this.isHovered = true;
        this.startLoop();
    }

    protected onPointerLeave() {
        this.isHovered = false;
    }

    protected onPointerDown(event: PointerEvent) {
        if (event.pointerType === 'mouse' && event.button !== 0) return;
        if (!this.startDrag(event.clientX, event.clientY)) return;

        const target = event.currentTarget as HTMLElement | null;

        this.dragPointerId = event.pointerId;
        this.dragTarget = target;
        target?.setPointerCapture(event.pointerId);
        event.preventDefault();
    }

    protected onPointerMove(event: PointerEvent) {
        if (event.pointerId !== this.dragPointerId) return;
        this.updateDragProgress(event.clientX, event.clientY);
    }

    protected onPointerUp(event: PointerEvent) {
        if (event.pointerId !== this.dragPointerId) return;
        this.endDrag();
    }

    protected onPointerCancel(event: PointerEvent) {
        if (event.pointerId !== this.dragPointerId) return;
        this.cleanupDrag();
    }

    ngOnDestroy() {
        this.cleanupDrag();
        this.stopLoop();
    }
}
