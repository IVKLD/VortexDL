import { NgZone } from '@angular/core';

export function registerPlayerShortcuts(
    zone: NgZone,
    hasTrack: () => boolean,
    togglePlay: () => void
): void {
    zone.runOutsideAngular(() => {
        window.addEventListener('keydown', (event: KeyboardEvent) => {
            if (event.code !== 'Space') return;
            const target = event.target as HTMLElement;

            if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable)) {
                return;
            }

            if (hasTrack()) {
                event.preventDefault();
                zone.run(togglePlay);
            }
        });
    });
}
