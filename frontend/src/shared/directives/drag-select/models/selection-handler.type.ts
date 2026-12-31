export interface SelectionHandler {
    has(id: number): boolean;
    hasSelection(): boolean;
    select(id: number): void;
    deselect(id: number): void;
    toggle(id: number): void;
}
