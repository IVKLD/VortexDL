import { getMemberName } from "./eslint.local-rules.mjs";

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

function isOverloadGroup(prev, next) {
    const prevKey = getMemberName(prev);
    const nextKey = getMemberName(next);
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

function findTagEnd(text, start) {
    let quote = "";
    for (let i = start; i < text.length; i += 1) {
        const char = text[i];
        if (quote) { if (char === quote) quote = ""; continue; }
        if (char === "\"" || char === "'") { quote = char; continue; }
        if (char === ">") return i;
    }
    return -1;
}

function findClosingBracketIssues(text) {
    const lineStarts = [0];
    for (let i = 0; i < text.length; i += 1) if (text[i] === "\n") lineStarts.push(i + 1);
    const locate = (offset, line = lineStarts.findLastIndex((start) => start <= offset)) => ({
        line: line + 1,
        column: offset - lineStarts[line],
    });
    const issues = [];
    let index = 0;
    while (index < text.length) {
        const char = text[index];
        const isComment = text.startsWith("<!--", index);
        const isInterpolation = text.startsWith("{{", index);
        const isClosingTag = char === "<" && text[index + 1] === "/";
        if (isComment || isInterpolation || isClosingTag) {
            const marker = isComment ? "-->" : isInterpolation ? "}}" : ">";
            const end = text.indexOf(marker, index + (isComment ? 4 : 2));
            index = end === -1 ? text.length : end + marker.length;
            continue;
        }
        const name = char === "<" ? /^[A-Za-z][A-Za-z0-9:-]*/.exec(text.slice(index + 1))?.[0] : null;
        if (!name) { index += 1; continue; }
        const attrsStart = index + 1 + name.length;
        if (!/[\s/>]/.test(text[attrsStart] ?? "")) { index += 1; continue; }
        const tagEnd = findTagEnd(text, attrsStart);
        if (tagEnd === -1) break;
        const closeStart = text[tagEnd - 1] === "/" ? tagEnd - 1 : tagEnd;
        const openLoc = locate(index);
        const closeLoc = locate(closeStart);
        if (closeLoc.line > openLoc.line) {
            const openPrefix = text.slice(lineStarts[openLoc.line - 1], index);
            const closePrefix = text.slice(lineStarts[closeLoc.line - 1], closeStart);
            const indent = /^\s*$/.test(openPrefix) ? openPrefix : " ".repeat(openPrefix.length);
            if (closePrefix !== indent) {
                let wsStart = closeStart;
                while (wsStart > index && /\s/.test(text[wsStart - 1])) wsStart -= 1;
                issues.push({ closeStart, closeLoc, indent, wsStart, tokenLength: tagEnd - closeStart + 1 });
            }
        }
        index = tagEnd + 1;
    }
    return issues;
}

export const htmlLayoutRule = {
    meta: {
        type: "layout",
        docs: {
            description: "Forbid compact or inline template layout and require closing brackets of multiline tags on their own line.",
        },
        fixable: "whitespace",
        schema: [],
        messages: {
            compactTags: "Put each structural element on its own line.",
            inlineDirective: "Template control-flow block content must start on its own line.",
            closingBracket: "Put the closing bracket of a multiline tag on its own line with the opening tag indentation.",
        },
    },
    create(context) {
        return {
            Program() {
                const text = context.sourceCode.text;
                const lines = text.split("\n");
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
                for (const issue of findClosingBracketIssues(text)) {
                    context.report({
                        loc: {
                            start: issue.closeLoc,
                            end: { line: issue.closeLoc.line, column: issue.closeLoc.column + issue.tokenLength },
                        },
                        messageId: "closingBracket",
                        fix: (fixer) => fixer.replaceTextRange([issue.wsStart, issue.closeStart], `\n${issue.indent}`),
                    });
                }
            },
        };
    },
};
