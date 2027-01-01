import { Injectable, signal } from '@angular/core';
import { fromEvent } from 'rxjs';
import { DragAction } from '@shared/directives/drag-select/models/drag-action.enum';
import { logError } from '@shared/utils/log-error.util';

@Injectable({ providedIn: 'root' })
export class DragSelectService {
    private resetTimer?: ReturnType<typeof setTimeout>;
    public readonly isDragActive = signal(false);

    public dragAction: DragAction = DragAction.Select;
    public justFinishedDrag = false;

    constructor() {
        fromEvent(window, 'mouseup').subscribe({
            next: () => this.isDragActive() && this.endDrag(),
            error: logError('Drag select mouseup error'),
        });
    }

    public startDrag(action: DragAction) {
        if (this.resetTimer !== undefined) {
            clearTimeout(this.resetTimer);
            this.resetTimer = undefined;
        }

        this.isDragActive.set(true);
        this.dragAction = action;
        this.justFinishedDrag = true;
    }

    public endDrag() {
        this.isDragActive.set(false);
        this.resetTimer = setTimeout(() => {
            this.justFinishedDrag = false;
            this.resetTimer = undefined;
        });
    }
}
