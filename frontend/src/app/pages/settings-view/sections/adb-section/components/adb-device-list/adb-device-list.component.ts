import {
  Component,
  DestroyRef,
  effect,
  inject,
  input,
  output,
  signal,
} from "@angular/core";
import { MatIcon } from "@angular/material/icon";
import { MatIconButton } from "@angular/material/button";
import { MatSlideToggle } from "@angular/material/slide-toggle";
import { MatFormField, MatLabel } from "@angular/material/form-field";
import { MatOption, MatSelect } from "@angular/material/select";
import { MatProgressBar } from "@angular/material/progress-bar";
import { FieldTree, FormField } from "@angular/forms/signals";
import { SettingsState } from "@app/pages/settings-view/settings.state";
import { AdbDeviceSettings } from "@app/pages/settings-view/models/settings-form.model";
import { StorageInfo } from "@app/pages/settings-view/models/adb-storage.model";
import { SettingsService } from "@app/pages/settings-view/settings.service";
import { NotificationService } from "@app/services/notification.service";
import {
  DownloadTrackingService,
  OperationProgress,
} from "@app/services/download-tracking.service";
import { MusicTracksViewState } from "@app/pages/music-tracks-view/music-tracks-view.state";
import { AsyncPipe } from "@angular/common";
import { finalize, Observable, of, shareReplay, switchMap } from "rxjs";
import { takeUntilDestroyed } from "@angular/core/rxjs-interop";
import { StatusBadgeComponent } from "@shared/components/status-badge/status-badge.component";
import { EmptyPaneComponent } from "@shared/components/empty-pane/empty-pane";

@Component({
  selector: "app-adb-device-list",
  imports: [
    MatIcon,
    MatIconButton,
    MatSlideToggle,
    MatFormField,
    MatLabel,
    FormField,
    MatSelect,
    MatOption,
    MatProgressBar,
    AsyncPipe,
    StatusBadgeComponent,
    EmptyPaneComponent,
  ],
  templateUrl: "./adb-device-list.component.html",
  styleUrl: "./adb-device-list.component.scss",
})
export class AdbDeviceListComponent {
  private readonly destroyRef = inject(DestroyRef);
  private readonly _settingsState = inject(SettingsState);

  private readonly settingsService = inject(SettingsService);
  private readonly notification = inject(NotificationService);
  private readonly tracksState = inject(MusicTracksViewState);
  private readonly tracking = inject(DownloadTrackingService);
  public readonly form = input.required<FieldTree<AdbDeviceSettings[]>>();
  public readonly connectedDevices = input<string[]>([]);
  public readonly refreshTrigger = input(0);
  private readonly _storagesCache = new Map<
    string,
    Observable<StorageInfo[]>
  >();
  private readonly _emptyStorages$ = of<StorageInfo[]>([]);
  private _lastRefreshTrigger = -1;

  protected readonly syncingDevices = signal<Set<string>>(new Set());
  public readonly remove = output<number>();

  constructor() {
    effect(() => {
      const connectedIds = new Set(this.connectedDevices());
      const refreshTrigger = this.refreshTrigger();
      const clearAll = refreshTrigger !== this._lastRefreshTrigger;
      this._lastRefreshTrigger = refreshTrigger;

      for (const deviceId of [...this._storagesCache.keys()]) {
        if (clearAll || !connectedIds.has(deviceId)) {
          this._storagesCache.delete(deviceId);
        }
      }
    });
  }

  private toggleSyncing(deviceId: string, isSyncing: boolean) {
    this.syncingDevices.update((set) => {
      const next = new Set(set);
      if (isSyncing) {
        next.add(deviceId);
      } else {
        next.delete(deviceId);
      }
      return next;
    });
  }

  protected getDeviceStorages(deviceId: string): Observable<StorageInfo[]> {
    if (!this.isDeviceConnected(deviceId)) {
      this._storagesCache.delete(deviceId);
      return this._emptyStorages$;
    }

    let obs = this._storagesCache.get(deviceId);
    if (!obs) {
      obs = this.settingsService
        .getDeviceStorages(deviceId)
        .pipe(shareReplay(1));
      this._storagesCache.set(deviceId, obs);
    }
    return obs;
  }

  protected isDeviceConnected(deviceId: string): boolean {
    return this.connectedDevices().includes(deviceId);
  }

  protected isSyncing(deviceId: string): boolean {
    return (
      this.syncingDevices().has(deviceId) ||
      this.getDeviceOperation(deviceId)?.done === false
    );
  }

  protected getDeviceOperation(deviceId: string): OperationProgress | undefined {
    const pullOp = this.tracking.getOperation(`adb-pull:${deviceId}`);
    if (pullOp && !pullOp.done) return pullOp;
    const syncOp = this.tracking.getOperation(`adb-sync:${deviceId}`);
    if (syncOp && !syncOp.done) return syncOp;
    return pullOp ?? syncOp;
  }

  protected operationPercent(op: OperationProgress): number {
    if (!op.total || op.total <= 0) return 0;
    return Math.min(100, Math.round((op.current / op.total) * 100));
  }

  protected syncDevice(deviceId: string) {
    this.toggleSyncing(deviceId, true);

    this.settingsService
      .syncDevice(deviceId)
      .pipe(
        switchMap(() => this.settingsService.scanDevice(deviceId)),
        finalize(() => this.toggleSyncing(deviceId, false)),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe({
        error: (err) =>
          console.error(`Failed to sync/scan device ${deviceId}:`, err),
      });
  }

  protected pullFromDevice(deviceId: string, mirror: boolean) {
    if (
      mirror &&
      !window.confirm(
        `Replace local library with tracks from ${deviceId}?\nLocal tracks not present on the player will be permanently deleted.`,
      )
    ) {
      return;
    }

    this.toggleSyncing(deviceId, true);

    this.settingsService
      .pullFromDevice(deviceId, mirror)
      .pipe(
        finalize(() => this.toggleSyncing(deviceId, false)),
        takeUntilDestroyed(this.destroyRef),
      )
      .subscribe({
        next: (res) => {
          const msg = mirror
            ? `Mirrored from ${deviceId}: ${res.pulled} imported, ${res.deleted} deleted`
            : `Imported ${res.pulled} tracks from ${deviceId}`;
          if (res.failed > 0) {
            this.notification.error(`${msg} (${res.failed} failed)`);
          } else {
            this.notification.success(msg);
          }
          this.tracksState.refresh().pipe(takeUntilDestroyed(this.destroyRef)).subscribe();
        },
        error: (err) => {
          console.error(`Failed to pull from device ${deviceId}:`, err);
          this.notification.error(`Failed to import from ${deviceId}`);
        },
      });
  }

  protected triggerSave() {
    this._settingsState.saveSettings();
  }
}
