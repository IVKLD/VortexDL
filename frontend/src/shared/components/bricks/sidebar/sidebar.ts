import { Component, inject } from '@angular/core';
import {MatIconButton} from '@angular/material/button';
import {MatTooltip} from '@angular/material/tooltip';
import {MatSidenav, MatSidenavContainer, MatSidenavContent} from '@angular/material/sidenav';
import {Router, RouterLink, RouterLinkActive} from '@angular/router';
import {LogoComponent} from '../../logo/logo';
import {ActiveDownloadsComponent} from '../../active-downloads/active-downloads';
import {ActiveOperationsComponent} from '../../active-operations/active-operations';
import {MatIcon} from '@angular/material/icon';
import {Header} from "@shared/components/bricks/header/header";
import {PlayerComponent} from '@shared/components/player/player';
import {DownloadTrackingService} from '@app/services/downloads/download-tracking.service';
import {NotificationService} from '@app/services/notifications/notification.service';
import {MatDialog} from '@angular/material/dialog';
import {
    ActiveDownloadErrorsComponent
} from '../../active-downloads/components/active-download-errors/active-download-errors.component';
import { ErrorsDialogComponent } from '../../active-downloads/components/active-download-errors/errors-dialog/errors-dialog.component';
import {PlayerService} from '@app/services/player/player.service';
import {SidebarNotifications} from '../../sidebar-notifications/sidebar-notifications';
import { SIDEBAR_NAV_ITEMS } from '@shared/components/bricks/sidebar/constants/sidebar-nav-items.constant';
import { LastPlaylistService } from '@app/services/playlist/last-playlist.service';
import { SidebarPlaylistCardComponent } from '@shared/components/bricks/sidebar/components/playlist-card/playlist-card.component';
import { ErrorsDialogResult } from '@shared/components/active-downloads/components/active-download-errors/errors-dialog/models/errors-dialog-result.enum';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-sidebar',
    imports: [
        RouterLinkActive,
        RouterLink,
        LogoComponent,
        ActiveDownloadsComponent,
        ActiveOperationsComponent,
        MatIcon,
        MatIconButton,
        MatTooltip,
        MatSidenavContainer,
        MatSidenav,
        MatSidenavContent,
        Header,
        PlayerComponent,
        ActiveDownloadErrorsComponent,
        SidebarNotifications,
        SidebarPlaylistCardComponent,
    ],
    templateUrl: './sidebar.html',
    styleUrl: './sidebar.scss',
})
export class Sidebar {
    private readonly dialog = inject(MatDialog);
    private readonly _router = inject(Router);
    private readonly _lastPlaylist = inject(LastPlaylistService);
    protected readonly tracking = inject(DownloadTrackingService);
    protected readonly notifications = inject(NotificationService);
    protected readonly player = inject(PlayerService);
    protected readonly navItems = SIDEBAR_NAV_ITEMS;
    protected readonly lastPlaylist = this._lastPlaylist.lastPlaylist;

    protected closePlaylist() {
        this._lastPlaylist.clear();
        if (!this._router.url.startsWith('/playlist')) return;
        this._router.navigate(['/search']);
    }

    protected openErrorsDialog() {
        this.dialog
            .open<ErrorsDialogComponent, string[], ErrorsDialogResult>(ErrorsDialogComponent, {
                data: this.tracking.errors(),
                width: '600px',
                maxWidth: '90vw',
            })
            .afterClosed()
            .subscribe({
                next: (result) => {
                    if (result === ErrorsDialogResult.ClearAll) this.tracking.clearError();
                },
                error: logError('Failed to open errors dialog'),
            });
    }
}
