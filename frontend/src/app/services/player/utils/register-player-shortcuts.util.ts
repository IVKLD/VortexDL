import { NgZone } from '@angular/core';

const INTERACTIVE_SELECTOR = [
    'button',
    'a',
    'input',
    'textarea',
    'select',
    'summary',
    'label',
    '[role="button"]',
    '[tabindex]',
    '[contenteditable]',
].join(', ');

function isInteractiveTarget(target: EventTarget | null): boolean {
    if (!(target instanceof Element)) return false;
    if (target.closest(INTERACTIVE_SELECTOR)) return true;
    return target.tagName.toLowerCase().startsWith('mat-');
}

export function registerPlayerShortcuts(
    zone: NgZone,
    hasTrack: () => boolean,
    togglePlay: () => void
) {
    zone.runOutsideAngular(() => window.addEventListener('keydown', (event: KeyboardEvent) => {
            if (event.code !== 'Space' || event.defaultPrevented || event.repeat) return;
            if (isInteractiveTarget(event.target)) return;
            if (!hasTrack()) return;

            event.preventDefault();
            zone.run(togglePlay);
        }));
}
