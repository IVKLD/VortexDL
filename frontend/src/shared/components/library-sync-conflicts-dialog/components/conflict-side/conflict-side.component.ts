import { Component, input } from '@angular/core';
import { MatIcon } from '@angular/material/icon';
import { FileSizePipe } from '@shared/pipes/file-size.pipe';
import { type ManifestEntry } from '@app/services/library-sync/models/manifest-entry.type';

@Component({
    selector: 'app-conflict-side',
    imports: [MatIcon, FileSizePipe],
    templateUrl: './conflict-side.component.html',
    styleUrl: './conflict-side.component.scss',
})
export class ConflictSideComponent {
    public readonly entry = input<ManifestEntry | null>(null);
    public readonly icon = input.required<string>();
    public readonly missingLabel = input.required<string>();
    public readonly selected = input(false);
    public readonly showDeviceName = input(false);
    public readonly side = input.required<string>();
    public readonly deviceName = input<string>();
}
