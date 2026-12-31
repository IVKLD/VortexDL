import { TestBed } from '@angular/core/testing';
import { provideAnimationsAsync } from '@angular/platform-browser/animations/async';
import { TrackRestrictionService } from '@app/services/track-restriction.service';
import { SearchTrackItemRdo } from '@app/pages/search-view/models/search-track-item-rdo.type';
import { SearchResultItemComponent } from './search-result-item';

function track(restriction?: SearchTrackItemRdo['restriction']): SearchTrackItemRdo {
    return {
        id: 1,
        artist: 'Artist',
        title: 'Track',
        duration: 180_000,
        playbackCount: null,
        genre: null,
        restriction,
    };
}

function badgeText(fixture: ReturnType<typeof TestBed.createComponent>): string {
    fixture.detectChanges();
    const badge = fixture.nativeElement.querySelector('app-track-restriction-badge') as HTMLElement | null;
    return badge?.textContent?.trim() ?? '';
}

function card(fixture: ReturnType<typeof TestBed.createComponent>): HTMLElement {
    fixture.detectChanges();
    return fixture.nativeElement.querySelector('app-music-card') as HTMLElement;
}

function overlay(fixture: ReturnType<typeof TestBed.createComponent>): HTMLButtonElement {
    fixture.detectChanges();
    return fixture.nativeElement.querySelector('.play-overlay') as HTMLButtonElement;
}

function menuItems(): HTMLButtonElement[] {
    return Array.from(document.querySelectorAll('.mat-mdc-menu-item')) as HTMLButtonElement[];
}

describe('SearchResultItemComponent restrictions', () => {
    beforeEach(() => {
        localStorage.clear();
        TestBed.configureTestingModule({ providers: [provideAnimationsAsync()] });
    });

    afterEach(() => {
        localStorage.clear();
        TestBed.resetTestingModule();
    });

    it('shows DRM and Go+ badges for API-classified tracks', () => {
        const fixture = TestBed.createComponent(SearchResultItemComponent);
        fixture.componentRef.setInput('track', track('drm'));
        expect(badgeText(fixture)).toContain('DRM');

        fixture.componentRef.setInput('track', track('go_plus'));
        expect(badgeText(fixture)).toContain('Go+');

        fixture.componentRef.setInput('track', track(null));
        expect(badgeText(fixture)).toBe('');
    });

    it('reactively shows a DRM badge after a runtime DRM mark', () => {
        const fixture = TestBed.createComponent(SearchResultItemComponent);
        fixture.componentRef.setInput('track', track(null));
        expect(badgeText(fixture)).toBe('');

        TestBed.inject(TrackRestrictionService).markDrm(1);
        expect(badgeText(fixture)).toContain('DRM');
    });

    it('marks DRM, Go+ and runtime-restricted cards restricted and disables the play overlay', () => {
        const fixture = TestBed.createComponent(SearchResultItemComponent);
        fixture.componentRef.setInput('track', track('drm'));
        expect(card(fixture).classList).toContain('restricted');
        expect(card(fixture).getAttribute('tabindex')).toBe('-1');
        expect(overlay(fixture).disabled).toBe(true);
        expect(overlay(fixture).getAttribute('aria-disabled')).toBe('true');
        expect(overlay(fixture).getAttribute('aria-label')).toContain('DRM-protected');

        fixture.componentRef.setInput('track', track('go_plus'));
        expect(card(fixture).classList).toContain('restricted');
        expect(overlay(fixture).disabled).toBe(true);

        fixture.componentRef.setInput('track', track(null));
        expect(card(fixture).classList).not.toContain('restricted');
        expect(overlay(fixture).disabled).toBe(false);
        TestBed.inject(TrackRestrictionService).markDrm(1);
        expect(card(fixture).classList).toContain('restricted');
        expect(overlay(fixture).disabled).toBe(true);
    });

    it('does not emit playTrack when clicking a restricted card overlay or Play menu item', async () => {
        const fixture = TestBed.createComponent(SearchResultItemComponent);
        fixture.componentRef.setInput('track', track('drm'));
        const playSpy = vi.fn();
        const detailsSpy = vi.fn();
        fixture.componentInstance.playTrack.subscribe(playSpy);
        fixture.componentInstance.openDetails.subscribe(detailsSpy);
        fixture.detectChanges();

        const button = overlay(fixture);
        button.click();
        button.dispatchEvent(new MouseEvent('click', { bubbles: true }));
        card(fixture).click();
        fixture.detectChanges();

        (fixture.nativeElement.querySelector('menu button') as HTMLButtonElement).click();
        fixture.detectChanges();
        await fixture.whenStable();
        const items = menuItems();
        expect(items.length).toBeGreaterThanOrEqual(2);
        expect(items[0]?.disabled).toBe(true);
        items[0]?.click();
        expect(playSpy).not.toHaveBeenCalled();

        const details = items.find((item) => item.textContent?.includes('Details'));
        details?.click();
        expect(detailsSpy).toHaveBeenCalledTimes(1);
        fixture.detectChanges();
    });

    it('keeps playable tracks clickable without restriction styling', () => {
        const fixture = TestBed.createComponent(SearchResultItemComponent);
        fixture.componentRef.setInput('track', track(null));
        const playSpy = vi.fn();
        fixture.componentInstance.playTrack.subscribe(playSpy);
        fixture.detectChanges();

        expect(card(fixture).classList).not.toContain('restricted');
        overlay(fixture).click();
        expect(playSpy).toHaveBeenCalledTimes(1);
    });
});
