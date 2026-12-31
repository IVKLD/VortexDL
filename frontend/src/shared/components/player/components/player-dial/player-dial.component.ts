import {Component, computed, effect, ElementRef, inject, input, OnDestroy, Renderer2, viewChild} from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { PlayerService } from '@app/services/player.service';
import {MatButton} from "@angular/material/button";

import { MatProgressSpinner } from '@angular/material/progress-spinner';
import { formatDurationSeconds } from '@shared/utils/format-duration-seconds.util';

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
        '(mousedown)': 'onMouseDown($event)',
        '(touchstart)': 'onTouchStart($event)',
        '(mouseenter)': 'onMouseEnter()',
        '(mouseleave)': 'onMouseLeave()'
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

    private dragMoveListener?: () => void;
    private dragUpListener?: () => void;
    
    private animationFrameId?: number;
    private lastText = '';

    private runLoop = (): void => {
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

    constructor() {
        effect(() => {
            this.player.isPlaying();
            this.player.progress();
            this.player.duration();
            this.isLoading();
            this.startLoop();
        });
    }

    private startLoop(): void {
        if (this.animationFrameId !== undefined) {
            return;
        }

        this.animationFrameId = requestAnimationFrame(this.runLoop);
    }

    private stopLoop(): void {
        if (this.animationFrameId !== undefined) {
            cancelAnimationFrame(this.animationFrameId);
            this.animationFrameId = undefined;
        }
    }

    private updateUI(): void {
        if (this.isLoading()) {
            this.renderer.setStyle(this.progressCircle().nativeElement, 'stroke-dashoffset', '276.46');

            if (this.isHovered || this.isDragging) {
                this.updateTimerText('--:-- / --:--');
            }

            return;
        }

        const duration = this.player.duration();
        const progress = this.isDragging ? this.dragProgress : this.player.progress();

        const ratio = duration > 0 ? Math.max(0, Math.min(1, progress / duration)) : 0;
        const offset = 276.46 * (1 - ratio);

        this.renderer.setStyle(this.progressCircle().nativeElement, 'stroke-dashoffset', `${offset}`);

        if (this.isHovered || this.isDragging) {
            this.updateTimerText(`${formatDurationSeconds(progress)} / ${formatDurationSeconds(duration)}`);
        }
    }

    private updateTimerText(text: string): void {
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

    private updateDragProgress(clientX: number, clientY: number): void {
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

    private endDrag(): void {
        if (this.isDragging) {
            this.player.seek(this.dragProgress);
        }

        this.cleanupDrag();
    }

    private cleanupDrag(): void {
        this.isDragging = false;

        if (this.dragMoveListener) {
            this.dragMoveListener();
            this.dragMoveListener = undefined;
        }

        if (this.dragUpListener) {
            this.dragUpListener();
            this.dragUpListener = undefined;
        }
    }

    protected onTogglePlay(event: Event): void {
        event.stopPropagation();

        if (this.isLoading()) {
            return;
        }

        this.player.togglePlay();
    }

    protected onMouseEnter(): void {
        this.isHovered = true;
        this.startLoop();
    }

    protected onMouseLeave(): void {
        this.isHovered = false;
    }

    protected onMouseDown(event: MouseEvent): void {
        if (!this.startDrag(event.clientX, event.clientY)) return;

        this.dragMoveListener = this.renderer.listen('document', 'mousemove', (moveEvent: MouseEvent) => {
            this.updateDragProgress(moveEvent.clientX, moveEvent.clientY);
        });

        this.dragUpListener = this.renderer.listen('document', 'mouseup', () => {
            this.endDrag();
        });
    }

    protected onTouchStart(event: TouchEvent): void {
        const touch = event.touches[0];
        if (!touch || !this.startDrag(touch.clientX, touch.clientY)) return;
        
        this.dragMoveListener = this.renderer.listen('document', 'touchmove', (moveEvent: TouchEvent) => {
            const moveTouch = moveEvent.touches[0];

            if (moveTouch) {
                this.updateDragProgress(moveTouch.clientX, moveTouch.clientY);
            }
        });

        this.dragUpListener = this.renderer.listen('document', 'touchend', () => {
            this.endDrag();
        });
    }

    ngOnDestroy(): void {
        this.cleanupDrag();
        this.stopLoop();
    }
}
