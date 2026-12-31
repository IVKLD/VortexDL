export interface SignalFieldErrors {
    invalid(): boolean;
    errors(): readonly { message?: string }[];
}
