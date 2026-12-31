import { inject, Injectable, signal } from "@angular/core";
import { MatDialog } from "@angular/material/dialog";
import { MusicTracksViewState } from "@app/pages/music-tracks-view/music-tracks-view.state";
import { MusicTracksService } from "@app/pages/music-tracks-view/music-tracks.service";
import { NotificationService } from "@app/services/notification.service";
import { PlayerService } from "@app/services/player.service";
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { ConfirmDialogComponent } from '@shared/components/dialogs/confirm/confirm-dialog.component';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { buildTrackStreamUrl } from '@app/services/player/utils/build-track-stream-url.util';
import { triggerBrowserDownload } from '@shared/utils/trigger-browser-download.util';
import { updateSet } from '@shared/utils/update-set.util';
import { type DownloadOptions } from '@app/services/models/download-options.type';
import { buildDirectDownloadUrl } from '@app/services/utils/build-direct-download-url.util';
import { DialogResult } from '@shared/models/dialog-result.enum';
import { finalize } from 'rxjs';

@Injectable({
  providedIn: "root",
})
export class TrackActionsService {
  private readonly _dialog = inject(MatDialog);
  private readonly _api = inject(MusicTracksService);
  private readonly _tracksState = inject(MusicTracksViewState);
  private readonly _notification = inject(NotificationService);
  private readonly _player = inject(PlayerService);
  private readonly _pending = signal<ReadonlySet<number>>(new Set());

  private setPending(id: number, pending: boolean) {
    this._pending.update((current) => updateSet(current, id, pending));
  }

  public isTrackActionPending(id: number): boolean {
    return this._pending().has(id);
  }

  public saveToLibrary(track: PlayableTrack) {
    if (this._tracksState.isTrackLocal(track.id)) {
      this._notification.info(`"${track.artist} – ${track.title}" is already in library`);
      return;
    }

    if (!track.permalinkUrl) {
      this._notification.error("Cannot save to library: missing track URL");
      return;
    }

    this.downloadFromUrl(track.permalinkUrl, {
      pendingTrackId: track.id,
      successMessage: `"${track.artist} – ${track.title}" queued for library`,
      errorMessage: "Failed to save to library",
    });
  }

  public sendToPlayer(track: PlayableTrack) {
    const isLocal = this._tracksState.isTrackLocal(track.id);
    const url = track.permalinkUrl ?? track.sourceUrl;

    if (!isLocal && !url) {
      this._notification.error("Cannot send to player: missing track URL");
      return;
    }

    this.setPending(track.id, true);
    const request$ = isLocal
      ? this._api.syncToPlayer()
      : this._api.downloadToPlayer(url!);
    request$.pipe(
      finalize(() => this.setPending(track.id, false))
    ).subscribe({
      next: () => this._notification.success(
          isLocal
            ? `Sending "${track.artist} – ${track.title}" to player...`
            : `"${track.artist} – ${track.title}" queued for download and player sync`,
        ),
      error: (err) => this._notification.error(parseErrorMessage(err, "Failed to send to player")),
    });
  }

  public downloadFromUrl(url: string, options: DownloadOptions = {}) {
    const pendingId = options.pendingTrackId;

    if (pendingId !== undefined) {
      this.setPending(pendingId, true);
    }

    this._api
      .download(url)
      .pipe(
        finalize(() => {
          if (pendingId !== undefined) this.setPending(pendingId, false);
          options.onSettled?.();
        })
      )
      .subscribe({
        next: () => {
          if (options.successMessage) this._notification.success(options.successMessage);
          options.onSuccess?.();
        },
        error: (err) => this._notification.error(parseErrorMessage(err, options.errorMessage ?? "Download failed")),
      });
  }

  public downloadTrack(track: PlayableTrack) {
    if (!track.permalinkUrl) {
      this._notification.error("Cannot download: missing track URL");
      return;
    }

    this.downloadFromUrl(track.permalinkUrl, {
      successMessage: `"${track.artist} – ${track.title}" queued`,
      errorMessage: "Download failed",
    });
  }

  public downloadDirectUrl(url: string, infoMessage?: string) {
    triggerBrowserDownload(buildDirectDownloadUrl(url));
    if (infoMessage) this._notification.info(infoMessage);
  }

  public downloadDirect(track: PlayableTrack) {
    if (!track.permalinkUrl) {
      this._notification.error("Cannot download: missing track URL");
      return;
    }

    this.downloadDirectUrl(
      track.permalinkUrl,
      `Downloading "${track.artist} – ${track.title}" to browser...`
    );
  }

  public download(track: PlayableTrack) {
    const format = track.format || AudioFormat.MP3;
    triggerBrowserDownload(
      buildTrackStreamUrl(track),
      `${track.artist} - ${track.title}.${format}`
    );
  }

  public delete(ids: number[]) {
    this._api.delete(ids).subscribe({
      next: () => {
        this._tracksState.removeTracks(ids);
        const currentId = this._player.currentTrack()?.id;

        if (currentId && ids.includes(currentId)) {
          this._player.next();
        }

        this._player.removeFromQueue(ids);
      },
    });
  }

  public deleteWithDialog(data: { title: string; id: number }) {
    const dialogData: ConfirmDialogData = {
      title: 'Delete track?',
      message: `"${data.title}" will be removed from your library.`,
      confirmLabel: 'Delete',
      icon: 'delete',
      danger: true,
    };

    this._dialog
      .open<ConfirmDialogComponent, ConfirmDialogData, DialogResult>(ConfirmDialogComponent, {
        data: dialogData,
        width: '420px',
        maxWidth: '95vw',
      })
      .afterClosed()
      .subscribe((result) => {
        if (result === DialogResult.Confirmed) this.delete([data.id]);
      });
  }

  public openSource(url: string) {
    window.open(url, "_blank");
  }
}
