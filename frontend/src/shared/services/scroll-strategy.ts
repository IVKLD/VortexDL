import {ScrollStrategy} from '@angular/cdk/overlay';
import {DOCUMENT, inject, Injectable} from "@angular/core";

@Injectable({providedIn: 'root'})
export class StickyAwareScrollStrategy implements ScrollStrategy {
    private document = inject(DOCUMENT);
    private isNestedOpen = false;
    private scrollTop = 0;

    attach() {
    }

    enable() {
        if (this.isNestedOpen) return;

        this.scrollTop =
            window.pageYOffset || this.document.documentElement.scrollTop;
        const body = this.document.body;

        body.style.overflow = 'hidden';

        this.isNestedOpen = true;
    }

    disable() {
        if (!this.isNestedOpen) return;

        const body = this.document.body;

        body.style.overflow = '';

        window.scrollTo(0, this.scrollTop);
        this.isNestedOpen = false;
    }
}
