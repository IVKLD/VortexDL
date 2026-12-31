import { FieldTree } from '@angular/forms/signals';

export interface HeaderSearchBind {
    formField: FieldTree<string>;
    onFocus?: () => void;
    onBlur?: () => void;
    onSubmit?: (query: string) => void;
}
