import {
  Component, effect, inject, input, output,
} from "@angular/core";
import { MatIcon } from "@angular/material/icon";
import { MatIconButton } from "@angular/material/button";
import { MatSlideToggle } from "@angular/material/slide-toggle";
import { MatFormField, MatLabel } from "@angular/material/form-field";
import { MatInput } from "@angular/material/input";
import { MatOption, MatSelect } from "@angular/material/select";
import { FieldTree, FormField } from "@angular/forms/signals";
import { SettingsState } from "@app/pages/settings-view/settings.state";
import { AdbDeviceSettings } from '@app/pages/settings-view/models/adb-device-settings.type';
import { StorageInfo } from '@app/pages/settings-view/models/storage-info.type';
import { AdbDeviceActionsService } from "@app/pages/settings-view/sections/adb-section/adb-device-actions.service";
import { AdbService } from "@app/pages/settings-view/sections/adb-section/adb.service";
import { AsyncPipe } from "@angular/common";
import { Observable, of, shareReplay } from "rxjs";
import { StatusBadgeComponent } from "@shared/components/status-badge/status-badge.component";
import { StatusBadgeVariant } from "@shared/components/status-badge/models/status-badge-variant.enum";
import { OperationProgressComponent } from '@shared/components/operation-progress/operation-progress.component';
import { EmptyPaneComponent } from "@shared/components/empty-pane/empty-pane";
import { OperationStatus } from '@app/services/models/operation-status.enum';

@Component({
  selector: "app-adb-device-list",
  imports: [
    MatIcon,
    MatIconButton,
    MatSlideToggle,
    MatFormField,
    MatLabel,
    MatInput,
    FormField,
    MatSelect,
    MatOption,
    AsyncPipe,
    StatusBadgeComponent,
    OperationProgressComponent,
    EmptyPaneComponent,
  ],
  templateUrl: "./adb-device-list.component.html",
  styleUrl: "./adb-device-list.component.scss",
})
export class AdbDeviceListComponent {
  private readonly adbService = inject(AdbService);
  protected readonly settingsState = inject(SettingsState);
  protected readonly actions = inject(AdbDeviceActionsService);
  public readonly form = input.required<FieldTree<AdbDeviceSettings[]>>();
  public readonly connectedDevices = input<string[]>([]);
  public readonly refreshTrigger = input(0);
  private readonly _storagesCache = new Map<
    string,
    Observable<StorageInfo[]>
  >();
  private readonly _emptyStorages$ = of<StorageInfo[]>([]);
  private _lastRefreshTrigger = -1;
  protected readonly StatusBadgeVariant = StatusBadgeVariant;
  protected readonly OperationStatus = OperationStatus;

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

  protected getDeviceStorages(deviceId: string): Observable<StorageInfo[]> {
    if (!this.isDeviceConnected(deviceId)) {
      this._storagesCache.delete(deviceId);
      return this._emptyStorages$;
    }

    let obs = this._storagesCache.get(deviceId);

    if (!obs) {
      obs = this.adbService
        .getDeviceStorages(deviceId)
        .pipe(shareReplay(1));
      this._storagesCache.set(deviceId, obs);
    }

    return obs;
  }

  protected isDeviceConnected(deviceId: string): boolean {
    return this.connectedDevices().includes(deviceId);
  }
}
