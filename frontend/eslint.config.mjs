import eslint from "@eslint/js";
import tseslint from "typescript-eslint";
import angular from "angular-eslint";
import {
    FORBIDDEN_DEEP,
    banDeepSelectorsRule,
    inputsBeforeUsageRule,
    sortClassMembersRule,
} from "./eslint.local-rules.mjs";

const MAX_LINES = 250;
const MAX_LINES_OPTIONS = {
    max: MAX_LINES,
    skipBlankLines: false,
    skipComments: false,
};

const localPlugin = {
    rules: {
        "ban-deep-selectors": banDeepSelectorsRule,
        "sort-class-members": sortClassMembersRule,
        "inputs-before-usage": inputsBeforeUsageRule,
    },
};

const scssFilesText = new Map();
const scssProcessor = {
    preprocess(text, filename) {
        scssFilesText.set(filename, text);
        return [{ text: "/* dummy */", filename: "dummy.js" }];
    },
    postprocess(messages, filename) {
        const text = scssFilesText.get(filename);
        scssFilesText.delete(filename);
        const errors = [];
        if (!text) return errors;

        const lines = text.split("\n");
        const lineCount = lines.length - (text.endsWith("\n") ? 1 : 0);
        if (lineCount > MAX_LINES) {
            errors.push({
                ruleId: "local/max-lines",
                severity: 2,
                message: `File has too many lines (${lineCount}). Maximum allowed is ${MAX_LINES}.`,
                line: MAX_LINES + 1,
                column: 1,
            });
        }

        const forbidden = FORBIDDEN_DEEP.map(pattern => ({
            pattern,
            message: `Usage of ${pattern} is strictly forbidden.`,
        }));
        lines.forEach((line, i) => {
            for (const item of forbidden) {
                const index = line.indexOf(item.pattern);
                if (index !== -1) {
                    errors.push({
                        ruleId: "local/ban-deep-selectors",
                        severity: 2,
                        message: item.message,
                        line: i + 1,
                        column: index + 1,
                    });
                }
            }
        });
        return errors;
    },
};

export default tseslint.config(
    {
        files: ["**/*.ts"],
        plugins: { local: localPlugin },
        extends: [
            eslint.configs.recommended,
            ...tseslint.configs.recommended,
            ...tseslint.configs.stylistic,
            ...angular.configs.tsRecommended,
        ],
        processor: angular.processInlineTemplates,
        rules: {
            "max-lines": ["error", MAX_LINES_OPTIONS],
            "@angular-eslint/directive-selector": [
                "error",
                { type: "attribute", prefix: "app", style: "camelCase" },
            ],
            "@angular-eslint/component-selector": [
                "error",
                { type: "element", prefix: "app", style: "kebab-case" },
            ],
            "@typescript-eslint/no-unused-vars": ["warn", {
                argsIgnorePattern: "^_",
                varsIgnorePattern: "^_",
                caughtErrorsIgnorePattern: "^_",
            }],
            "@typescript-eslint/no-empty-function": "off",
            "@typescript-eslint/consistent-type-definitions": "off",
            "@typescript-eslint/no-explicit-any": "error",
            "local/ban-deep-selectors": "error",
            "local/sort-class-members": "error",
            "local/inputs-before-usage": "error",
            "no-restricted-syntax": [
                "error",
                {
                    selector: "MemberExpression[object.name='ViewEncapsulation'][property.name='None']",
                    message: "Usage of ViewEncapsulation.None is strictly forbidden.",
                },
            ],
        },
    },
    {
        files: ["**/*.html"],
        extends: [
            ...angular.configs.templateRecommended,
            ...angular.configs.templateAccessibility,
        ],
        rules: {
            "max-lines": ["error", MAX_LINES_OPTIONS],
            "@angular-eslint/template/prefer-self-closing-tags": "error",
            "@angular-eslint/template/label-has-associated-control": ["error", {
                controlComponents: [
                    "input", "textarea", "select", "meter", "progress", "output",
                    "app-custom-input", "my-awesome-select",
                ],
            }],
        },
    },
    {
        files: ["**/*.scss", "**/*.css"],
        processor: scssProcessor,
    },
);
