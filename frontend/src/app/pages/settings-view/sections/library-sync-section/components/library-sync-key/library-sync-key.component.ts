import { Component, inject } from '@angular/core';
import { MatButton } from '@angular/material/button';
import { MatIcon } from '@angular/material/icon';
import { LibrarySyncKeyState } from '../../library-sync-key.state';

@Component({
    selector: 'app-library-sync-key',
    imports: [MatButton, MatIcon],
    templateUrl: './library-sync-key.component.html',
    styleUrl: './library-sync-key.component.scss',
})
export class LibrarySyncKeyComponent {
    protected readonly key = inject(LibrarySyncKeyState);
}
