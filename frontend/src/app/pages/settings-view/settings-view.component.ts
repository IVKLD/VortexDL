import { Component, inject } from '@angular/core';
import { MatButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { FormRoot } from '@angular/forms/signals';
import { SettingsState } from './settings.state';
import { SettingsSaveState } from './models/settings-save-state.enum';
import { SoundcloudSectionComponent } from './sections/soundcloud-section/soundcloud-section.component';
import { DownloadsSectionComponent } from './sections/downloads-section/downloads-section.component';
import { NetworkSectionComponent } from './sections/network-section/network-section.component';
import { AdbSectionComponent } from './sections/adb-section/adb-section.component';
import { LibrarySyncSectionComponent } from './sections/library-sync-section/library-sync-section.component';
import { SyncSectionComponent } from './sections/sync-section/sync-section.component';

@Component({
    selector: 'app-settings-view',
    imports: [
        FormRoot,
        MatButton,
        MatIcon,
        SoundcloudSectionComponent,
        DownloadsSectionComponent,
        NetworkSectionComponent,
        AdbSectionComponent,
        LibrarySyncSectionComponent,
        SyncSectionComponent,
    ],
    templateUrl: './settings-view.component.html',
    styleUrl: './settings-view.component.scss',
})
export class SettingsView {
    protected readonly state = inject(SettingsState);
    protected readonly SettingsSaveState = SettingsSaveState;
}
