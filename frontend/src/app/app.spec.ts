import { TestBed } from '@angular/core/testing';
import { provideHttpClient } from '@angular/common/http';
import { provideHttpClientTesting } from '@angular/common/http/testing';
import { provideRouter } from '@angular/router';
import { App } from './app';
import { routes } from './app.routes';
import { SIDEBAR_NAV_ITEMS } from '@shared/components/bricks/sidebar/sidebar-nav';

describe('App shell and navigation integrity', () => {
    beforeEach(async () => {
        await TestBed.configureTestingModule({
            imports: [App],
            providers: [provideHttpClient(), provideHttpClientTesting(), provideRouter(routes)],
        }).compileComponents();
    });

    afterEach(() => {
        TestBed.resetTestingModule();
    });

    it('every sidebar link resolves to a configured route with header metadata', () => {
        for (const item of SIDEBAR_NAV_ITEMS) {
            const path = item.path === '/' ? '' : item.path.replace(/^\//, '');
            const route = routes.find(r => r.path === path);
            expect(route, `missing route for sidebar link ${item.path}`).toBeTruthy();
            expect(route?.title, `missing title for ${item.path}`).toBeTruthy();
            expect(route?.data?.header?.title, `missing header metadata for ${item.path}`).toBeTruthy();
        }

        for (const route of routes) {
            const link = route.path === '' ? '/' : `/${route.path}`;
            expect(
                SIDEBAR_NAV_ITEMS.some(item => item.path === link),
                `route "${route.path}" is not reachable from the sidebar`,
            ).toBe(true);
        }
    });

    it('renders the application shell (sidebar + router outlet)', async () => {
        const fixture = TestBed.createComponent(App);
        await fixture.whenStable();
        expect(fixture.nativeElement.querySelector('app-sidebar')).toBeTruthy();
        expect(fixture.nativeElement.querySelector('router-outlet')).toBeTruthy();
    });
});
