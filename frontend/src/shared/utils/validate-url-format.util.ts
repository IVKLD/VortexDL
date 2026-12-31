import { SchemaPath, validate } from '@angular/forms/signals';

export const validateUrlFormat = (
    path: SchemaPath<string>,
    predicate: (value: string) => boolean,
    kind: string,
    message: string,
) => {
    validate(path, ctx => {
        const value = ctx.value().trim();
        if (!value) return null;
        return predicate(value) ? null : { kind, message };
    });
};
