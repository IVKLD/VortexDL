import { TestBed } from '@angular/core/testing';
import { ListViewShellComponent } from './list-view-shell';

describe('ListViewShellComponent', () => {
    beforeEach(() => {
        TestBed.configureTestingModule({});
    });

    afterEach(() => {
        TestBed.resetTestingModule();
    });

    it('does not dim results when loading is true', () => {
        const fixture = TestBed.createComponent(ListViewShellComponent);
        fixture.componentRef.setInput('loading', true);
        fixture.componentRef.setInput('hasResults', true);
        fixture.detectChanges();

        const resultsPane = fixture.nativeElement.querySelector('.results-pane') as HTMLElement;

        expect(resultsPane.classList).toContain('visible');
        expect(resultsPane.classList).not.toContain('dimmed');
        expect(resultsPane.style.opacity).toBe('');
    });
});
