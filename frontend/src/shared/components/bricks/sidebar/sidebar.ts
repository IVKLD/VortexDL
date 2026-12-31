import { Component, inject } from '@angular/core';
import {MatButton} from '@angular/material/button';
import {MatSidenav, MatSidenavContainer, MatSidenavContent} from '@angular/material/sidenav';
import {RouterLink, RouterLinkActive} from '@angular/router';
import {LogoComponent} from '../../logo/logo';
import {ActiveDownloadsComponent} from '../../active-downloads/active-downloads';
import {ActiveOperationsComponent} from '../../active-operations/active-operations';
import {MatIcon} from '@angular/material/icon';
import {Header} from "@shared/components/bricks/header/header";
import {PlayerComponent} from '@shared/components/player/player';
import {DownloadTrackingService} from '@app/services/download-tracking.service';
import {NotificationService} from '@app/services/notification.service';
import {MatDialog} from '@angular/material/dialog';
import {
    ActiveDownloadErrorsComponent
} from '../../active-downloads/components/active-download-errors/active-download-errors.component';
import { ErrorsDialogComponent } from '../../active-downloads/components/active-download-errors/errors-dialog/errors-dialog.component';
import { ErrorsDialogResult } from '@shared/components/active-downloads/components/active-download-errors/errors-dialog/models/errors-dialog-result.enum';
import {PlayerService} from '@app/services/player.service';
import {SidebarNotifications} from '../../sidebar-notifications/sidebar-notifications';
import { SIDEBAR_NAV_ITEMS } from '@shared/components/bricks/sidebar/utils/sidebar-nav-items.util';

@Component({
    selector: 'app-sidebar',
    imports: [
        RouterLinkActive,
        RouterLink,
        LogoComponent,
        ActiveDownloadsComponent,
        ActiveOperationsComponent,
        MatIcon,
        MatButton,
        MatSidenavContainer,
        MatSidenav,
        MatSidenavContent,
        Header,
        PlayerComponent,
        ActiveDownloadErrorsComponent,
        SidebarNotifications,
    ],
    templateUrl: './sidebar.html',
    styleUrl: './sidebar.scss',
})
export class Sidebar {
    private readonly dialog = inject(MatDialog);
    protected readonly tracking = inject(DownloadTrackingService);
    protected readonly notifications = inject(NotificationService);
    protected readonly player = inject(PlayerService);
    protected readonly navItems = SIDEBAR_NAV_ITEMS;

    protected openErrorsDialog() {
        this.dialog
            .open(ErrorsDialogComponent, {
                data: this.tracking.errors(),
                width: '600px',
                maxWidth: '90vw',
            })
            .afterClosed()
            .subscribe((result) => {
                if (result === ErrorsDialogResult.Clear) {
                    this.tracking.clearError();
                }
            });
    }
}
