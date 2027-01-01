import { inject, Injectable, signal } from '@angular/core';
import { FieldTree } from '@angular/forms/signals';
import { finalize } from 'rxjs';
import { takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { AdbService } from './adb.service';
import { WebSocketService } from '@shared/services/websocket.service';
import { AdbDeviceSettings } from '@app/pages/settings-view/models/adb-device-settings.type';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { logError } from '@shared/utils/log-error.util';

@Injectable()
export class AdbState {
    private readonly _api = inject(AdbService);
    private readonly _ws = inject(WebSocketService);

    public readonly connectedDevices = signal<string[]>([]);
    public readonly isRefreshing = signal(false);
    public readonly refreshTrigger = signal(0);

    constructor() {
        this.refreshDevices();

        this._ws
            .connect<string[]>('/api/devices/ws')
            .pipe(takeUntilDestroyed())
            .subscribe({
                next: this.connectedDevices.set,
                error: logError('ADB devices WebSocket error'),
            });
    }

    public refreshDevices() {
        this.isRefreshing.set(true);
        this.refreshTrigger.update((count) => count + 1);
        this._api
            .getAdbDevices()
            .pipe(finalize(() => this.isRefreshing.set(false)))
            .subscribe({
                next: this.connectedDevices.set,
                error: logError('Failed to get connected ADB devices'),
            });
    }

    public syncDevicesWithConfig(form: FieldTree<SettingsFormModel['adb']>) {
        const devices = this.connectedDevices();
        const current = [...form.devices().value()];
        let changed = false;

        for (const id of devices) {
            if (!current.some((d) => d.deviceId === id)) {
                current.push({
                    deviceId: id,
                    remoteMusicDir: '',
                    enabled: false,
                });
                changed = true;
            }
        }

        if (changed) {
            form.devices().value.set(current);
            form.devices().markAsDirty();
        }
    }

    public removeDevice(form: FieldTree<SettingsFormModel['adb']>, index: number) {
        form.devices().value.update((current: AdbDeviceSettings[]) => current.filter((_, i) => i !== index));
        form.devices().markAsDirty();
    }
}
