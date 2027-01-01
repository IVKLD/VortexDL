import { Component, DestroyRef, Injector, inject, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatDivider } from '@angular/material/divider';
import { FieldTree } from '@angular/forms/signals';
import { toObservable, takeUntilDestroyed } from '@angular/core/rxjs-interop';
import { combineLatest } from 'rxjs';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SettingsSwitchCardComponent } from '../../components/settings-switch-card/settings-switch-card.component';
import { AdbDeviceListComponent } from './components/adb-device-list/adb-device-list.component';
import { AdbState } from './adb.state';
import { AdbService } from './adb.service';
import { AdbDeviceActionsService } from './adb-device-actions.service';
import { SettingsState } from '../../settings.state';
import { logError } from '@shared/utils/log-error.util';

@Component({
    selector: 'app-adb-section',
    imports: [
        MatIcon,
        MatIconButton,
        MatDivider,
        SettingsSwitchCardComponent,
        AdbDeviceListComponent,
    ],
    providers: [AdbState, AdbService, AdbDeviceActionsService],
    templateUrl: './adb-section.component.html',
    styleUrl: './adb-section.component.scss',
})
export class AdbSectionComponent {
    protected readonly state = inject(AdbState);
    protected readonly settingsState = inject(SettingsState);

    public readonly form = input.required<FieldTree<SettingsFormModel['adb']>>();

    constructor() {
        const injector = inject(Injector);
        const destroyRef = inject(DestroyRef);

        combineLatest([
            this.settingsState.configLoaded$,
            toObservable(this.form, { injector }),
            toObservable(this.state.connectedDevices, { injector }),
        ])
            .pipe(takeUntilDestroyed(destroyRef))
            .subscribe({
                next: ([, form]) => this.state.syncDevicesWithConfig(form),
                error: logError('Failed to sync devices'),
            });
    }
}
