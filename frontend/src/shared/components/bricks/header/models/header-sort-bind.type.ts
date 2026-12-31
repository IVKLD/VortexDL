import { Signal } from '@angular/core';

export interface HeaderSortBind<T = unknown> {
    value: Signal<T>;
    onSortChange: (value: T) => void;
}
