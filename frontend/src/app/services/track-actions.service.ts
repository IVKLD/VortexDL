import { inject, Injectable, signal } from "@angular/core";
import { MatDialog } from "@angular/material/dialog";
import { MusicDetailModal } from "@app/pages/music-tracks-view/music-detail-modal/music-detail-modal";
import { MusicTracksViewState } from "@app/pages/music-tracks-view/music-tracks-view.state";
import { MusicTracksService } from "@app/pages/music-tracks-view/music-tracks.service";
import { NotificationService } from "@app/services/notification.service";
import { PlayerService } from "@app/services/player.service";
import { parseErrorMessage } from '@shared/utils/parse-error-message.util';
import { DialogDeleteTrack } from '@shared/components/dialogs/delete-track/delete-track';
import { DialogDeleteTrackData } from '@shared/components/dialogs/delete-track/models/dialog-delete-track-data.type';
import { AudioFormat } from '@shared/models/audio-format.enum';
import { PlayableTrack } from '@shared/models/playable-track.type';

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

  private setPending(id: number, pending: boolean): void {
    this._pending.update((current) => {
      const next = new Set(current);

      if (pending) {
        next.add(id);
      } else {
        next.delete(id);
      }

      return next;
    });
  }

  public isTrackActionPending(id: number): boolean {
    return this._pending().has(id);
  }

  public saveToLibrary(track: PlayableTrack): void {
    if (this._tracksState.isTrackLocal(track.id)) {
      this._notification.info(`"${track.artist} – ${track.title}" is already in library`);
      return;
    }

    if (!track.permalinkUrl) {
      this._notification.error("Cannot save to library: missing track URL");
      return;
    }

    this.setPending(track.id, true);
    this._api.download(track.permalinkUrl).subscribe({
      next: () => {
        this.setPending(track.id, false);
        this._notification.success(`"${track.artist} – ${track.title}" queued for library`);
      },
      error: (err) => {
        this.setPending(track.id, false);
        this._notification.error(parseErrorMessage(err, "Failed to save to library"));
      },
    });
  }

  public sendToPlayer(track: PlayableTrack): void {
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
    request$.subscribe({
      next: () => {
        this.setPending(track.id, false);
        this._notification.success(
          isLocal
            ? `Sending "${track.artist} – ${track.title}" to player...`
            : `"${track.artist} – ${track.title}" queued for download and player sync`,
        );
      },
      error: (err) => {
        this.setPending(track.id, false);
        this._notification.error(parseErrorMessage(err, "Failed to send to player"));
      },
    });
  }

  public enqueueDownload(track: PlayableTrack): void {
    if (!track.permalinkUrl) {
      this._notification.error("Cannot download: missing track URL");
      return;
    }

    this._api.download(track.permalinkUrl).subscribe({
      next: () => this._notification.success(`"${track.artist} – ${track.title}" queued`),
      error: (err) => this._notification.error(parseErrorMessage(err, "Download failed")),
    });
  }

  public downloadDirect(track: PlayableTrack): void {
    if (!track.permalinkUrl) {
      this._notification.error("Cannot download: missing track URL");
      return;
    }

    this._api.downloadDirect(track.permalinkUrl);
    this._notification.info(`Downloading "${track.artist} – ${track.title}" to browser...`);
  }

  public download(track: PlayableTrack) {
    const format = track.format || AudioFormat.MP3;
    const link = document.createElement("a");
    link.href = `/api/stream/${track.id}`;
    link.download = `${track.artist} - ${track.title}.${format}`;
    link.click();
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
    this._dialog
      .open<DialogDeleteTrack, DialogDeleteTrackData>(DialogDeleteTrack, {
        data: { title: data.title },
      })
      .afterClosed()
      .subscribe((result) => {
        if (result) {
          this.delete([data.id]);
        }
      });
  }

  public openDetails(track: PlayableTrack) {
    const fullTrack =
      this._tracksState.tracks().find((t) => t.id === track.id) ?? track;
    this._dialog.open(MusicDetailModal, {
      data: fullTrack,
      maxWidth: "500px",
      width: "100%",
    });
  }

  public openSource(url: string): void {
    window.open(url, "_blank");
  }
}
