import { Injectable, signal } from '@angular/core';
import { fromEvent } from 'rxjs';
import { DragAction } from '@shared/directives/drag-select/models/drag-action.enum';

@Injectable({ providedIn: 'root' })
export class DragSelectService {
    public readonly isDragActive = signal(false);

    public dragAction: DragAction = DragAction.Select;
    public justFinishedDrag = false;

    constructor() {
        fromEvent(window, 'mouseup').subscribe(() => {
            if (this.isDragActive()) this.endDrag();
        });
    }

    public startDrag(action: DragAction) {
        this.isDragActive.set(true);
        this.dragAction = action;
        this.justFinishedDrag = true;
    }

    public endDrag() {
        this.isDragActive.set(false);
    }
}
