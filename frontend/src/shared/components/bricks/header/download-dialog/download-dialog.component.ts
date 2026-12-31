import { Component, inject, signal } from '@angular/core';
import {TrackActionsService} from "@app/services/track-actions.service";
import {DOWNLOAD_HISTORY} from "@app/services/download-history.token";
import {DialogRef} from "@angular/cdk/dialog";
import {form, FormField, pattern, required} from "@angular/forms/signals";
import { FieldErrorDirective } from '@shared/directives/field-error.directive';
import {MatError, MatFormField, MatHint, MatInput, MatLabel} from "@angular/material/input";
import {MatIcon} from "@angular/material/icon";
import {MatDialogActions, MatDialogClose, MatDialogContent, MatDialogTitle} from "@angular/material/dialog";
import {MatList, MatListItem} from "@angular/material/list";
import {MatButton, MatIconButton} from "@angular/material/button";

import {PlatformChipComponent} from "@shared/components/platform-chip/platform-chip.component";
import {PlatformPipe} from "@shared/pipes/platform.pipe";
import {SUPPORTED_DOWNLOAD_URL_PATTERN} from "@shared/constants/supported-download-url-pattern.constant";

@Component({
    selector: 'app-download-dialog',
    imports: [
        MatError,
        MatIcon,
        MatHint,
        MatDialogContent,
        MatFormField,
        MatLabel,
        FormField,
        FieldErrorDirective,
        MatInput,
        MatList,
        MatListItem,
        MatIconButton,
        MatDialogActions,
        MatButton,
        MatDialogClose,
        MatDialogTitle,
        PlatformChipComponent,
        PlatformPipe,
    ],
    templateUrl: './download-dialog.component.html',
    styleUrl: './download-dialog.component.scss',
})
export class DownloadDialogComponent {
    private readonly _actions = inject(TrackActionsService);
    private readonly _historyService = inject(DOWNLOAD_HISTORY);
    private readonly _dialogRef = inject(DialogRef);
    private readonly _urlValue = signal('');

    protected readonly isDownloading = signal(false);
    protected readonly history = this._historyService.history;
    protected readonly urlField = form(this._urlValue, (f) => {
        required(f, {message: 'URL is required'});
        pattern(f, SUPPORTED_DOWNLOAD_URL_PATTERN, {message: 'Invalid SoundCloud or YouTube URL'});
    });

    protected removeFromHistory(item: string) {
        this._historyService.remove(item);
    }

    protected applyHistoryItem(item: string) {
        this.urlField().reset(item);
    }

    protected onDownload() {
        if (this.urlField().invalid() || this.isDownloading()) return;
        const url = this.urlField().value().trim();
        if (!url) return;

        this.isDownloading.set(true);
        this._actions.downloadFromUrl(url, {
            errorMessage: 'Download failed',
            onSuccess: () => {
                this._historyService.add(url);
                this._dialogRef.close();
            },
            onSettled: () => this.isDownloading.set(false),
        });
    }

    protected onDownloadDirect() {
        if (this.urlField().invalid()) return;
        const url = this.urlField().value().trim();
        if (!url) return;

        this._historyService.add(url);
        this._actions.downloadDirectUrl(url);
        this._dialogRef.close();
    }
}
