export interface OperationProgress {
    id: string;
    label: string;
    phase: string;
    current: number;
    total: number | null;
    done: boolean;
    error: string | null;
}
