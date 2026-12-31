export const FORBIDDEN_DEEP = ["::ng-deep", "::v-deep", "/deep/"];

function isInputProperty(node) {
    if (!node || node.type !== "PropertyDefinition") return false;
    const value = node.value;
    if (value?.type !== "CallExpression") return false;
    const callee = value.callee;
    if (callee.type === "Identifier" && callee.name === "input") return true;
    return callee.type === "MemberExpression"
        && callee.object?.type === "Identifier"
        && callee.object.name === "input";
}

export function getMemberName(node, fallback = null) {
    if (node.key?.type === "Identifier") return node.key.name;
    if (node.key?.type === "Literal") return String(node.key.value);
    if (node.type === "MethodDefinition" && node.kind === "constructor") return "constructor";
    return fallback;
}

function getMemberRank(node) {
    const access = node.accessibility === "private" ? 0 : node.accessibility === "protected" ? 1 : 2;
    const isMethod = node.type === "MethodDefinition" || node.type === "TSDeclareFunction";
    const isProperty = node.type === "PropertyDefinition" || node.type === "ClassProperty";
    const isInject = isProperty && node.value?.type === "CallExpression"
        && node.value.callee?.type === "Identifier" && node.value.callee.name === "inject";
    if (isInject) return access + 1;
    if (isInputProperty(node)) return 5;
    if (node.type === "MethodDefinition" && node.kind === "constructor") return 15;
    if (node.static === true) {
        const base = access === 0 ? 1 : access === 1 ? 2 : 3;
        if (isProperty) return base;
        if (isMethod) return base + 3;
    } else {
        if (isProperty) return 10 + access;
        if (isMethod) return 20 + access;
    }
    return 50;
}

export const banDeepSelectorsRule = {
    meta: {
        type: "problem",
        docs: { description: "Ban ::ng-deep, ::v-deep, and /deep/ in TypeScript files" },
        schema: [],
    },
    create(context) {
        const report = (node, text) => {
            for (const term of FORBIDDEN_DEEP) {
                if (text.includes(term)) {
                    context.report({ node, message: `Usage of ${term} is strictly forbidden.` });
                }
            }
        };
        return {
            Literal(node) {
                if (typeof node.value === "string") report(node, node.value);
            },
            TemplateLiteral(node) {
                for (const quasi of node.quasis) report(quasi, quasi.value.raw);
            },
        };
    },
};

export const sortClassMembersRule = {
    meta: {
        type: "suggestion",
        docs: {
            description: "Enforce sorting of class members: private first, then protected, then public. First inject() properties, then constructor.",
        },
        fixable: "code",
        schema: [],
    },
    create(context) {
        const sourceCode = context.sourceCode;
        return {
            ClassBody(node) {
                const members = node.body.filter(m => m.type !== "EmptyStatement");
                if (members.length <= 1) return;
                let lastRank = -1;
                let outOfOrder = null;
                for (const member of members) {
                    const rank = getMemberRank(member);
                    if (rank < lastRank) {
                        outOfOrder = member;
                        break;
                    }
                    lastRank = rank;
                }
                if (!outOfOrder) return;
                context.report({
                    node: outOfOrder,
                    message: `Class member '${getMemberName(outOfOrder, "unknown")}' is out of order. Enforce private first, then protected, then public. First inject() properties, then constructor, then methods.`,
                    fix(fixer) {
                        const texts = [];
                        let lastEnd = node.range[0] + 1;
                        members.forEach((current, index) => {
                            texts.push({
                                text: sourceCode.text.slice(lastEnd, current.range[1]),
                                rank: getMemberRank(current),
                                index,
                            });
                            lastEnd = current.range[1];
                        });
                        const tail = sourceCode.text.slice(lastEnd, node.range[1] - 1);
                        texts.sort((a, b) => a.rank - b.rank || a.index - b.index);
                        return fixer.replaceTextRange(
                            [node.range[0] + 1, node.range[1] - 1],
                            texts.map(t => t.text).join("") + tail,
                        );
                    },
                });
            },
        };
    },
};

function findThisReferences(node, targetName) {
    const references = [];
    const traverse = n => {
        if (!n || typeof n !== "object") return;
        if (Array.isArray(n)) {
            for (const child of n) traverse(child);
            return;
        }
        if (n.type === "MemberExpression" && n.object?.type === "ThisExpression"
            && n.property?.type === "Identifier" && n.property.name === targetName) {
            references.push(n);
        }
        for (const key of Object.keys(n)) {
            if (key !== "parent") traverse(n[key]);
        }
    };
    traverse(node);
    return references;
}

const SIDE_EFFECT_TYPES = new Set([
    "AssignmentExpression",
    "AwaitExpression",
    "CallExpression",
    "ChainExpression",
    "ImportExpression",
    "NewExpression",
    "TaggedTemplateExpression",
    "UpdateExpression",
    "YieldExpression",
]);

function isSideEffectExpression(node) {
    if (SIDE_EFFECT_TYPES.has(node.type)) return true;
    return node.type === "UnaryExpression" && node.operator === "void";
}

export const noUnnecessaryArrowBracesRule = {
    meta: {
        type: "suggestion",
        docs: {
            description: "Disallow unnecessary block braces around single-expression arrow function bodies.",
        },
        fixable: "code",
        schema: [],
        messages: {
            unnecessaryBraces: "Unexpected block statement surrounding a single expression arrow body.",
        },
    },
    create(context) {
        const sourceCode = context.sourceCode;
        return {
            ArrowFunctionExpression(node) {
                const body = node.body;
                if (body.type !== "BlockStatement") return;
                if (body.body.length !== 1) return;
                const statement = body.body[0];
                if (statement.type !== "ExpressionStatement") return;
                if (statement.directive) return;
                if (!isSideEffectExpression(statement.expression)) return;
                if (sourceCode.getCommentsInside(body).length > 0) return;
                const expressionText = sourceCode.getText(statement.expression);
                context.report({
                    node: body,
                    messageId: "unnecessaryBraces",
                    fix(fixer) {
                        return fixer.replaceText(body, expressionText);
                    },
                });
            },
        };
    },
};

export const inputsBeforeUsageRule = {
    meta: {
        type: "problem",
        docs: { description: "Enforce signal inputs to be declared above any class members that use them." },
        schema: [],
    },
    create(context) {
        return {
            ClassBody(node) {
                const members = node.body.filter(m => m.type !== "EmptyStatement");
                const inputsMap = new Map();
                members.forEach((member, index) => {
                    if (isInputProperty(member)) {
                        inputsMap.set(getMemberName(member, "member"), { node: member, index });
                    }
                });
                if (inputsMap.size === 0) return;
                members.forEach((member, i) => {
                    const memberName = getMemberName(member, "member");
                    for (const [inputName, inputInfo] of inputsMap.entries()) {
                        if (member === inputInfo.node || i >= inputInfo.index) continue;
                        const refs = findThisReferences(member, inputName);
                        if (refs.length > 0) {
                            context.report({
                                node: refs[0],
                                message: `Input property '${inputName}' must be declared above '${memberName}' (or any members that use it).`,
                            });
                        }
                    }
                });
            },
        };
    },
};
