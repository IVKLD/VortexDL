const RAW_TEXT_ELEMENTS = new Set(["style", "script"]);
const TAG_NAME = /^[A-Za-z][A-Za-z0-9:-]*/;

function findTagEnd(text, start) {
    let quote = "";
    for (let i = start; i < text.length; i += 1) {
        const char = text[i];
        if (quote) {
            if (char === quote) quote = "";
            continue;
        }
        if (char === "\"" || char === "'") {
            quote = char;
            continue;
        }
        if (char === ">") return i;
    }
    return -1;
}

function skipWhitespace(text, index, end) {
    let i = index;
    while (i < end && /\s/.test(text[i])) i += 1;
    return i;
}

function readQuotedValue(text, start, end) {
    const quote = text[start];
    let i = start + 1;
    while (i < end && text[i] !== quote) i += 1;
    return i < end ? i + 1 : i;
}

function readUnquotedValue(text, start, end) {
    let i = start;
    while (i < end && !/\s/.test(text[i])) i += 1;
    return i;
}

function readAttributeValue(text, start, end) {
    if (text[start] === "\"" || text[start] === "'") return readQuotedValue(text, start, end);
    return readUnquotedValue(text, start, end);
}

function parseAttributes(text, start, end) {
    const attributes = [];
    let index = start;
    while (index < end) {
        index = skipWhitespace(text, index, end);
        if (index >= end) break;
        const attrStart = index;
        while (index < end && !/[\s=]/.test(text[index])) index += 1;
        const nameEnd = index;
        const afterName = skipWhitespace(text, index, end);
        if (text[afterName] === "=") {
            const valueStart = skipWhitespace(text, afterName + 1, end);
            index = readAttributeValue(text, valueStart, end);
        } else {
            index = nameEnd;
        }
        const raw = text.slice(attrStart, index);
        attributes.push({ raw, hasNewline: raw.includes("\n") });
    }
    return attributes;
}

function getIndent(text, tagStart) {
    const lineStart = text.lastIndexOf("\n", tagStart - 1) + 1;
    const prefix = text.slice(lineStart, tagStart);
    return /^\s*$/.test(prefix) ? prefix : " ".repeat(prefix.length);
}

function formatTag(tagName, attributes, indent, isSelfClosing) {
    const attrIndent = `${indent}    `;
    const lines = [`<${tagName}`];
    for (const attribute of attributes) lines.push(`${attrIndent}${attribute.raw}`);
    lines.push(`${indent}${isSelfClosing ? "/>" : ">"}`);
    return lines.join("\n");
}

function findRawElementEnd(text, tagName, from) {
    const closing = new RegExp(`</${tagName}\\s*>`, "i").exec(text.slice(from));
    if (closing) return from + closing.index + closing[0].length;
    return text.length;
}

function skipNonTag(text, index) {
    if (text.startsWith("<!--", index)) {
        const end = text.indexOf("-->", index + 4);
        return end === -1 ? text.length : end + 3;
    }
    if (text.startsWith("{{", index)) {
        const end = text.indexOf("}}", index + 2);
        return end === -1 ? text.length : end + 2;
    }
    if (text[index + 1] === "/" || text[index + 1] === "!") {
        const end = text.indexOf(">", index + 2);
        return end === -1 ? text.length : end + 1;
    }
    return null;
}

function formatOpeningTag(text, tagStart, tagName) {
    const attrsStart = tagStart + 1 + tagName.length;
    const tagEnd = findTagEnd(text, attrsStart);
    if (tagEnd === -1) return null;
    let contentEnd = tagEnd - 1;
    while (contentEnd >= attrsStart && /\s/.test(text[contentEnd])) contentEnd -= 1;
    const isSelfClosing = text[contentEnd] === "/";
    const attributesEnd = isSelfClosing ? contentEnd : contentEnd + 1;
    const attributes = parseAttributes(text, attrsStart, attributesEnd);
    if (attributes.length <= 1) return { tagEnd, formatted: null };
    if (attributes.some((attribute) => attribute.hasNewline)) return { tagEnd, formatted: null };
    const indent = getIndent(text, tagStart);
    const formatted = formatTag(tagName, attributes, indent, isSelfClosing);
    const original = text.slice(tagStart, tagEnd + 1);
    return { tagEnd, formatted: formatted === original ? null : formatted };
}

export const htmlAttributesColumnRule = {
    meta: {
        type: "layout",
        docs: {
            description: "Require each attribute of an opening tag with multiple attributes on its own line.",
        },
        fixable: "code",
        schema: [],
        messages: {
            columnAttributes: "Put each attribute on its own line and the closing bracket on a separate line with the opening tag indentation.",
        },
    },
    create(context) {
        const sourceCode = context.sourceCode;
        return {
            Program() {
                const text = sourceCode.text;
                let index = 0;
                while (index < text.length) {
                    const skipped = text[index] === "<" ? skipNonTag(text, index) : null;
                    if (skipped !== null) {
                        index = skipped;
                        continue;
                    }
                    if (text[index] !== "<") {
                        index += 1;
                        continue;
                    }
                    const nameMatch = TAG_NAME.exec(text.slice(index + 1));
                    if (!nameMatch) {
                        index += 1;
                        continue;
                    }
                    const tagName = nameMatch[0];
                    const attrsStart = index + 1 + tagName.length;
                    if (!/[\s/>]/.test(text[attrsStart] ?? "")) {
                        index += 1;
                        continue;
                    }
                    const result = formatOpeningTag(text, index, tagName);
                    if (!result) break;
                    if (RAW_TEXT_ELEMENTS.has(tagName.toLowerCase())) {
                        index = findRawElementEnd(text, tagName, result.tagEnd + 1);
                        continue;
                    }
                    if (result.formatted) {
                        const start = index;
                        const formatted = result.formatted;
                        context.report({
                            loc: {
                                start: sourceCode.getLocFromIndex(start),
                                end: sourceCode.getLocFromIndex(result.tagEnd + 1),
                            },
                            messageId: "columnAttributes",
                            fix: (fixer) => fixer.replaceTextRange([start, result.tagEnd + 1], formatted),
                        });
                    }
                    index = result.tagEnd + 1;
                }
            },
        };
    },
};
