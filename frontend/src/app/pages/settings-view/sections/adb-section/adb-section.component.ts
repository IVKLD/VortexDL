import { Component, effect, inject, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { MatIconButton } from '@angular/material/button';
import { MatDivider } from '@angular/material/divider';
import { FieldTree } from '@angular/forms/signals';
import { SettingsFormModel } from '@app/pages/settings-view/models/settings-form-model.type';
import { SettingsSwitchCardComponent } from '../../components/settings-switch-card/settings-switch-card.component';
import { AdbDeviceListComponent } from './components/adb-device-list/adb-device-list.component';
import { AdbState } from './adb.state';
import { SettingsState } from '../../settings.state';

@Component({
    selector: 'app-adb-section',
    imports: [
        MatIcon,
        MatIconButton,
        MatDivider,
        SettingsSwitchCardComponent,
        AdbDeviceListComponent,
    ],
    providers: [AdbState],
    templateUrl: './adb-section.component.html',
    styleUrl: './adb-section.component.scss',
})
export class AdbSectionComponent {
    protected readonly state = inject(AdbState);
    protected readonly settingsState = inject(SettingsState);

    public readonly form = input.required<FieldTree<SettingsFormModel['adb']>>();

    constructor() {
        effect(() => {
            // Never mutate the form with auto-discovered devices before server settings arrive,
            // otherwise the initial GET is skipped because the form is already dirty.
            if (!this.settingsState.loaded()) {
                return;
            }
            this.state.syncDevicesWithConfig(this.form());
        });
    }
}
