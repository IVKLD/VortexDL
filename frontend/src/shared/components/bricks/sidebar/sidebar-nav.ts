export interface SidebarNavItem {
    path: string;
    icon: string;
    label: string;
    exact?: boolean;
}

export const SIDEBAR_NAV_ITEMS: SidebarNavItem[] = [
    {
        path: '/',
        icon: 'dashboard',
        label: 'Dashboard',
        exact: true,
    },
    {
        path: '/musics',
        icon: 'library_music',
        label: 'Library',
    },
    {
        path: '/search',
        icon: 'travel_explore',
        label: 'Search',
    },
    {
        path: '/settings',
        icon: 'settings',
        label: 'Settings',
    },
];
