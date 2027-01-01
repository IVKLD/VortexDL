import { Component, computed, inject, signal } from '@angular/core';
import {ActivatedRoute, NavigationEnd, Router} from '@angular/router';
import { HeaderFeature } from '@shared/components/bricks/header/models/header-feature.enum';
import { HeaderConfig } from '@shared/components/bricks/header/models/header-config.type';
import { HeaderSearchBind } from '@shared/components/bricks/header/models/header-search-bind.type';
import { HeaderSortBind } from '@shared/components/bricks/header/models/header-sort-bind.type';
import {filter} from 'rxjs';
import {takeUntilDestroyed} from '@angular/core/rxjs-interop';
import {MusicLibraryState} from '@app/services/library/music-library.state';
import { logError } from '@shared/utils/log-error.util';

import {MatFormField, MatPrefix} from '@angular/material/form-field';
import {MatInput} from '@angular/material/input';
import {MatIcon} from '@angular/material/icon';
import {FormField} from '@angular/forms/signals';
import {MatButton} from '@angular/material/button';
import {MatMenu, MatMenuItem, MatMenuTrigger} from '@angular/material/menu';
import {MatTooltip} from '@angular/material/tooltip';
import {ButtonGroup} from '@shared/components/button-group/button-group';

import {MatDialog} from '@angular/material/dialog';
import {DownloadTrackingService} from '@app/services/downloads/download-tracking.service';
import {SoundcloudSyncService} from '@app/services/downloads/soundcloud-sync.service';
import {DownloadDialogComponent} from './download-dialog/download-dialog.component';
import packageJson from '@package';

@Component({
    selector: 'app-header',
    imports: [
        MatFormField, MatInput, MatPrefix, MatIcon, FormField,
        MatButton, MatMenu, MatMenuItem, MatMenuTrigger, MatTooltip, ButtonGroup
    ],
    templateUrl: './header.html',
    styleUrl: './header.scss',
})
export class Header {
    private readonly _router = inject(Router);
    private readonly _route = inject(ActivatedRoute);

    private readonly _musicState = inject(MusicLibraryState);

    private readonly _dialog = inject(MatDialog);
    private readonly _downloadTracking = inject(DownloadTrackingService);
    protected readonly sync = inject(SoundcloudSyncService);

    protected readonly version = packageJson.version;

    protected readonly Feature = HeaderFeature;
    protected readonly config = signal<HeaderConfig | undefined>(undefined);
    protected readonly searchBind = signal<HeaderSearchBind | null>(null);
    protected readonly sortBind = signal<HeaderSortBind<unknown> | null>(null);
    protected readonly tracksCount = computed(() => this._musicState.tracks().length);

    protected readonly isSyncing = computed(() =>
        this.sync.isSyncing() ||
        this._downloadTracking.syncingUrls().length > 0 ||
        this._downloadTracking.activeDownloads().length > 0
    );

    protected readonly activeSortLabel = computed(() => {
        const bind = this.sortBind();
        if (!bind) return '';
        const val = bind.value();
        const opt = this.config()?.sortOptions?.find(o => o.value === val);
        return opt ? (opt.shortLabel || opt.label) : '';
    });

    constructor() {
        this.updateHeader();

        this._router.events.pipe(
            filter(event => event instanceof NavigationEnd),
            takeUntilDestroyed()
        ).subscribe({
            next: () => this.updateHeader(),
            error: logError('Header navigation error'),
        });
    }

    private updateHeader() {
        let route = this._route.root;

        while (route.firstChild) {
            route = route.firstChild;
        }

        const data = route.snapshot.data;
        this.config.set(data['header']);
        this.searchBind.set(data['headerSearch'] || null);
        this.sortBind.set(data['headerSort'] || null);
    }

    protected hasFeature(feature: HeaderFeature): boolean {
        return this.config()?.features.includes(feature) ?? false;
    }

    protected onSearchKeydown(event: KeyboardEvent) {
        const bind = this.searchBind();

        if (event.key === 'Enter' && bind && bind.onSubmit) {
            bind.onSubmit(bind.formField().value().trim());
        }
    }

    protected openDownloadDialog() {
        this._dialog.open(DownloadDialogComponent, {
            maxWidth: '450px',
            width: '100%',
            autoFocus: 'input',
        });
    }
}

