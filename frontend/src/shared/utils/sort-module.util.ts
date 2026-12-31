import { SortComparator } from '@shared/models/sort-comparator.type';

export class SortModule<T, TOption extends string> {
    private readonly _comparators: Record<TOption, SortComparator<T>>;

    constructor(comparators: Record<TOption, SortComparator<T>>) {
        this._comparators = comparators;
    }

    public sort(items: readonly T[], option: TOption): T[] {
        return [...items].sort(this._comparators[option]);
    }
}
