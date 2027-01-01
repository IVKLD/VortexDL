import { inject, Injectable, signal } from "@angular/core";
import { MusicLibraryState } from "@app/services/library/music-library.state";
import { MusicTracksService } from "@app/services/library/music-tracks.service";
import { NotificationService } from "@app/services/notifications/notification.service";
import { PlayerService } from "@app/services/player/player.service";
import { ConfirmDialogService } from '@shared/components/dialogs/confirm/confirm-dialog.service';
import { type ConfirmDialogData } from '@shared/components/dialogs/confirm/models/confirm-dialog-data.type';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { PlayableTrack } from '@shared/models/playable-track.type';
import { buildTrackStreamUrl } from '@app/services/player/utils/build-track-stream-url.util';
import { triggerBrowserDownload } from '@shared/utils/trigger-browser-download.util';
import { updateSet } from '@shared/utils/update-set.util';
import { type DownloadOptions } from '@app/services/downloads/models/download-options.type';
import { buildDirectDownloadUrl } from '@app/services/downloads/utils/build-direct-download-url.util';
import { finalize } from 'rxjs';
import { withNotification } from '@app/services/notifications/utils/with-notification.util';
import { logError } from '@shared/utils/log-error.util';

@Injectable({
  providedIn: "root",
})
export class TrackActionsService {
  private readonly _confirm = inject(ConfirmDialogService);
  private readonly _api = inject(MusicTracksService);
  private readonly _tracksState = inject(MusicLibraryState);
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
      finalize(() => this.setPending(track.id, false)),
      withNotification(
        this._notification,
        isLocal
          ? `Sending "${track.artist} – ${track.title}" to player...`
          : `"${track.artist} – ${track.title}" queued for download and player sync`,
        "Failed to send to player",
      ),
    ).subscribe({
      error: logError('Failed to send to player'),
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
        }),
        withNotification(
          this._notification,
          options.successMessage ?? null,
          options.errorMessage ?? "Download failed",
        ),
      )
      .subscribe({
        next: () => options.onSuccess?.(),
        error: logError('Failed to download track'),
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
    this._api.delete(ids).pipe(
      withNotification(this._notification, null, "Failed to delete track"),
    ).subscribe({
      next: () => {
        this._player.removeFromQueue(ids);
        this._tracksState.removeTracks(ids);
      },
      error: logError('Failed to delete track'),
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

    this._confirm.open(dialogData, '420px').then((confirmed) => {
      if (confirmed) this.delete([data.id]);
    });
  }

  public openSource(url: string) {
    window.open(url, "_blank");
  }
}
