import { Directive, inject, input, output } from '@angular/core';
import { INTERACTIVE_CHILD_SELECTOR } from './constants/interactive-child-selector.constant';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { EMPTY, filter, fromEvent, Subject, switchMap, takeUntil, tap, timer } from 'rxjs';
import { DragAction } from '@shared/directives/drag-select/models/drag-action.enum';
import { DragSelectService } from './drag-select.service';
import { SelectableItem } from '@shared/directives/drag-select/models/selectable-item.type';
import { SelectionHandler } from '@shared/directives/drag-select/models/selection-handler.type';
import { logError } from '@shared/utils/log-error.util';

@Directive({
    selector: '[appDragSelect]',
    host: {
        '(mousedown)': 'onMouseDown($event)',
        '(mouseenter)': 'onMouseEnter()',
        '(click)': 'onClick($event)',
    },
})
export class DragSelectDirective<T extends SelectableItem> {
    private readonly _dragService = inject(DragSelectService);

    public readonly item = input.required<T>({ alias: 'appDragSelect' });
    public readonly selection = input.required<SelectionHandler>();
    private readonly _press$ = new Subject<MouseEvent>();
    public readonly itemClick = output<T>();

    constructor() {
        this._press$
            .pipe(
                switchMap((event) => {
                    const isSelected = this.selection().has(this.item().id);
                    const action: DragAction = isSelected ? DragAction.Deselect : DragAction.Select;

                    if (this.selection().hasSelection()) {
                        this._dragService.startDrag(action);
                        this.applyAction(action);
                        return EMPTY;
                    }

                    const { clientX: startX, clientY: startY } = event;

                    return timer(250).pipe(
                        takeUntil(
                            fromEvent<MouseEvent>(window, 'mousemove').pipe(
                                filter((m) => Math.hypot(m.clientX - startX, m.clientY - startY) > 8),
                            ),
                        ),
                        takeUntil(fromEvent(window, 'mouseup')),
                        tap(() => {
                            this._dragService.startDrag(action);
                            this.applyAction(action);
                        }),
                    );
                }),
                takeUntilDestroyed(),
            )
            .subscribe({
                error: logError('Drag select gesture error'),
            });
    }

    private applyAction(action: DragAction) {
        if (action === DragAction.Deselect) {
            this.selection().deselect(this.item().id);
        } else {
            this.selection().select(this.item().id);
        }
    }

    private isInteractiveChild(target: EventTarget | null, host: EventTarget | null): boolean {
        if (!(target instanceof Element)) return false;
        const interactive = target.closest(INTERACTIVE_CHILD_SELECTOR);
        if (!interactive || interactive === host) return false;
        return !(host instanceof Element) || host.contains(interactive);
    }

    protected onMouseDown(event: MouseEvent) {
        if (event.button !== 0) return;
        if (this.isInteractiveChild(event.target, event.currentTarget)) return;
        this._press$.next(event);
    }

    protected onMouseEnter() {
        if (this._dragService.isDragActive()) {
            this.applyAction(this._dragService.dragAction);
        }
    }

    protected onClick(event: MouseEvent) {
        if (this._dragService.justFinishedDrag) {
            event.preventDefault();
            event.stopPropagation();
            this._dragService.justFinishedDrag = false;
            return;
        }

        if (this.selection().hasSelection()) {
            this.selection().toggle(this.item().id);
        } else {
            this.itemClick.emit(this.item());
        }
    }
}
