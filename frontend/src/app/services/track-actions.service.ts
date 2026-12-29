import { inject, Injectable } from "@angular/core";
import { MatDialog } from "@angular/material/dialog";
import { MusicDetailModal } from "@app/pages/music-tracks-view/music-detail-modal/music-detail-modal";
import { MusicTracksViewState } from "@app/pages/music-tracks-view/music-tracks-view.state";
import { MusicTracksService } from "@app/pages/music-tracks-view/music-tracks.service";
import { NotificationService } from "@app/services/notification.service";
import { PlayerService } from "@app/services/player.service";
import { parseErrorMessage } from "@shared/error-utils";
import {
  DialogDeleteTrack,
  DialogDeleteTrackData,
} from "@shared/components/dialogs/delete-track/delete-track";
import { AudioFormat, PlayableTrack } from "@shared/models/music-track.model";

@Injectable({
  providedIn: "root",
})
export class TrackActionsService {
  private readonly _dialog = inject(MatDialog);
  private readonly _api = inject(MusicTracksService);
  private readonly _tracksState = inject(MusicTracksViewState);
  private readonly _notification = inject(NotificationService);
  private readonly _player = inject(PlayerService);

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
