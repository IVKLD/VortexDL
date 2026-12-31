import eslint from "@eslint/js";
import tseslint from "typescript-eslint";
import angular from "angular-eslint";
import {
    FORBIDDEN_DEEP,
    banDeepSelectorsRule,
    inputsBeforeUsageRule,
    noUnnecessaryArrowBracesRule,
    sortClassMembersRule,
} from "./eslint.local-rules.mjs";
import {
    classMemberSpacingRule,
    entitySpacingRule,
    htmlLayoutRule,
} from "./eslint.spacing-rules.mjs";
import { htmlAttributesColumnRule } from "./eslint.html-rules.mjs";

const MAX_LINES = 250;
const MAX_LINES_OPTIONS = {
    max: MAX_LINES,
    skipBlankLines: false,
    skipComments: false,
};
const NO_MULTIPLE_EMPTY_LINES_OPTIONS = {
    max: 1,
    maxEOF: 1,
    maxBOF: 0,
};

const localPlugin = {
    rules: {
        "ban-deep-selectors": banDeepSelectorsRule,
        "sort-class-members": sortClassMembersRule,
        "inputs-before-usage": inputsBeforeUsageRule,
        "no-unnecessary-arrow-braces": noUnnecessaryArrowBracesRule,
        "entity-spacing": entitySpacingRule,
        "class-member-spacing": classMemberSpacingRule,
        "html-layout": htmlLayoutRule,
        "html-attributes-column": htmlAttributesColumnRule,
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

        let blankRun = 0;
        for (let i = 0; i < lineCount; i += 1) {
            if (lines[i].trim() === "") {
                blankRun += 1;
                if (blankRun > 1) {
                    errors.push({
                        ruleId: "no-multiple-empty-lines",
                        severity: 2,
                        message: "More than 1 blank line not allowed.",
                        line: i + 1,
                        column: 1,
                    });
                }
            } else {
                blankRun = 0;
            }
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
            "no-multiple-empty-lines": ["error", NO_MULTIPLE_EMPTY_LINES_OPTIONS],
            "max-statements-per-line": ["error", { max: 1 }],
            "padding-line-between-statements": ["error",
                { blankLine: "always", prev: "import", next: "*" },
                { blankLine: "any", prev: "import", next: "import" },
                { blankLine: "always", prev: "multiline-block-like", next: "*" },
                { blankLine: "always", prev: "*", next: "multiline-block-like" },
            ],
            "local/entity-spacing": "error",
            "local/class-member-spacing": "error",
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
            "local/ban-deep-selectors": "error",
            "local/sort-class-members": "error",
            "local/inputs-before-usage": "error",
            "local/no-unnecessary-arrow-braces": "error",
            "arrow-body-style": ["error", "as-needed"],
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
        plugins: { local: localPlugin },
        extends: [
            ...angular.configs.templateRecommended,
            ...angular.configs.templateAccessibility,
        ],
        rules: {
            "max-lines": ["error", MAX_LINES_OPTIONS],
            "no-multiple-empty-lines": ["error", NO_MULTIPLE_EMPTY_LINES_OPTIONS],
            "local/html-layout": "error",
            "local/html-attributes-column": "error",
            "@angular-eslint/template/prefer-self-closing-tags": "error",
            "@angular-eslint/template/label-has-associated-control": ["error", {
                controlComponents: [
                    "input", "textarea", "select", "meter", "progress", "output",
                ],
            }],
        },
    },
    {
        files: ["**/*.scss", "**/*.css"],
        processor: scssProcessor,
    },
);
