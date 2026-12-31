const BLANK_LINE_TYPES = new Set([
    "TSInterfaceDeclaration",
    "TSTypeAliasDeclaration",
    "TSEnumDeclaration",
    "TSModuleDeclaration",
    "TSDeclareFunction",
    "ClassDeclaration",
    "FunctionDeclaration",
    "VariableDeclaration",
    "ExportNamedDeclaration",
    "ExportDefaultDeclaration",
    "ExportAllDeclaration",
]);

function isImport(node) {
    return node.type === "ImportDeclaration";
}

function isVariable(node) {
    return node.type === "VariableDeclaration";
}

function isFieldMember(node) {
    return node.type === "PropertyDefinition"
        || node.type === "AccessorProperty"
        || node.type === "ClassProperty"
        || node.type === "TSAbstractPropertyDefinition";
}

function isOverloadSignature(node) {
    return node.type === "MethodDefinition"
        && node.value?.type === "TSEmptyBodyFunctionExpression";
}

function getMemberKey(node) {
    if (node.key?.type === "Identifier") return node.key.name;
    if (node.key?.type === "Literal") return String(node.key.value);
    if (node.type === "MethodDefinition" && node.kind === "constructor") return "constructor";
    return null;
}

function isOverloadGroup(prev, next) {
    const prevKey = getMemberKey(prev);
    const nextKey = getMemberKey(next);
    if (prevKey === null || prevKey !== nextKey) return false;
    return isOverloadSignature(prev) || isOverloadSignature(next);
}

function insertBlankLineFix(fixer, sourceCode, prevNode, nextNode) {
    const lastToken = sourceCode.getLastToken(prevNode);
    if (!lastToken) return null;
    const sameLine = nextNode.loc.start.line <= prevNode.loc.end.line;
    return fixer.insertTextAfter(lastToken, sameLine ? "\n\n" : "\n");
}

export const entitySpacingRule = {
    meta: {
        type: "layout",
        docs: {
            description: "Require a blank line between top-level entities and forbid fused declarations.",
        },
        fixable: "whitespace",
        schema: [],
        messages: {
            expectedBlankLine: "Expected a blank line between top-level declarations.",
        },
    },
    create(context) {
        const sourceCode = context.sourceCode;
        return {
            Program(node) {
                let prev = null;
                for (const current of node.body) {
                    if (!prev) {
                        prev = current;
                        continue;
                    }
                    const skip = isImport(prev)
                        || (isVariable(prev) && isVariable(current))
                        || !BLANK_LINE_TYPES.has(current.type);
                    if (!skip && current.loc.start.line - prev.loc.end.line <= 1) {
                        context.report({
                            node: current,
                            messageId: "expectedBlankLine",
                            fix(fixer) {
                                return insertBlankLineFix(fixer, sourceCode, prev, current);
                            },
                        });
                    }
                    prev = current;
                }
            },
        };
    },
};

export const classMemberSpacingRule = {
    meta: {
        type: "layout",
        docs: {
            description: "Require class members on separate lines and blank lines around methods.",
        },
        fixable: "whitespace",
        schema: [],
        messages: {
            expectedNewline: "Each class member must start on a new line.",
            expectedBlankLine: "Expected a blank line between class members.",
        },
    },
    create(context) {
        const sourceCode = context.sourceCode;
        return {
            ClassBody(node) {
                const members = node.body.filter((member) => member.type !== "EmptyStatement");
                for (let i = 1; i < members.length; i += 1) {
                    const prev = members[i - 1];
                    const current = members[i];
                    const gap = current.loc.start.line - prev.loc.end.line;
                    if (gap <= 0) {
                        context.report({
                            node: current,
                            messageId: "expectedNewline",
                            fix(fixer) {
                                const lastToken = sourceCode.getLastToken(prev);
                                if (!lastToken) return null;
                                return fixer.insertTextAfter(lastToken, "\n\n");
                            },
                        });
                        continue;
                    }
                    if (gap > 1) continue;
                    if (isFieldMember(prev) && isFieldMember(current)) continue;
                    if (isOverloadGroup(prev, current)) continue;
                    context.report({
                        node: current,
                        messageId: "expectedBlankLine",
                        fix(fixer) {
                            const lastToken = sourceCode.getLastToken(prev);
                            if (!lastToken) return null;
                            return fixer.insertTextAfter(lastToken, "\n");
                        },
                    });
                }
            },
        };
    },
};

const STRUCTURAL_TAG = /<(?:div|section|header|footer|table|thead|tbody|tr|td|th|ul|ol|li|h[1-6]|app-[a-z-]+|mat-form-field|mat-select|mat-option|mat-label|mat-error|mat-hint|mat-divider|button)(?=[\s/>])/g;
const INLINE_DIRECTIVE_CONTENT = /@(?:if|for|switch|else)\b[^{]*\{(?!\s*$).*\S/;

export const htmlLayoutRule = {
    meta: {
        type: "layout",
        docs: {
            description: "Forbid several structural template elements or inline control-flow blocks on one line.",
        },
        schema: [],
        messages: {
            compactTags: "Put each structural element on its own line.",
            inlineDirective: "Template control-flow block content must start on its own line.",
        },
    },
    create(context) {
        return {
            Program() {
                const lines = context.sourceCode.text.split("\n");
                lines.forEach((line, index) => {
                    const tags = line.match(STRUCTURAL_TAG) ?? [];
                    if (tags.length > 1) {
                        context.report({
                            loc: { start: { line: index + 1, column: 0 }, end: { line: index + 1, column: line.length } },
                            messageId: "compactTags",
                        });
                    }
                    if (INLINE_DIRECTIVE_CONTENT.test(line.trim())) {
                        context.report({
                            loc: { start: { line: index + 1, column: 0 }, end: { line: index + 1, column: line.length } },
                            messageId: "inlineDirective",
                        });
                    }
                });
            },
        };
    },
};
