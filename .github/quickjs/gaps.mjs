// Lists what JavaScript code takes from its environment, read from the code
// itself rather than from a list: the free names it reads (resolved through
// the scopes of the program, so a local `structuredClone` does not count),
// the properties it reads from those names (`Object.groupBy`), and every
// property name it reads or calls on anything (`x.toSorted()`).
//
// The parser is meriyah from the solver's own library script, so nothing
// else is installed for it.
//
//   node gaps.mjs uses <lib script> <name>=<file> ...   -> JSON on stdout
//   node gaps.mjs probe <uses.json>                      -> probe script
//
// The probe script is plain ES5: it runs unchanged in Node and in the
// core's QuickJS and prints what of the uses each one has.

import { readFileSync } from "node:fs";
import vm from "node:vm";

// A new context has only the language's own globals; Node's web ones
// (structuredClone, atob, TextEncoder, ...) are lent to it, so code runs
// there as it would in Node or Deno.
function context() {
  const sandbox = vm.createContext({});
  const own = new Set(vm.runInContext("Object.getOwnPropertyNames(globalThis)", sandbox));
  for (const name of Object.getOwnPropertyNames(globalThis)) {
    if (own.has(name) || name === "global" || name === "process" || name === "require") continue;
    if (!/^[a-zA-Z]/.test(name) || ["Buffer", "module", "exports"].includes(name)) continue;
    const d = Object.getOwnPropertyDescriptor(globalThis, name);
    if (d) Object.defineProperty(sandbox, name, d);
  }
  return sandbox;
}

function parser(libFile) {
  const sandbox = context();
  vm.runInContext(`${readFileSync(libFile, "utf8")}\nthis.lib = lib;`, sandbox);
  const lib = sandbox.lib?.lib ?? sandbox.lib;
  if (!lib?.meriyah?.parse) throw new Error(`${libFile} has no meriyah`);
  return lib.meriyah.parse;
}

// Scopes -------------------------------------------------------------------

class Scope {
  constructor(parent, isFunction) {
    this.parent = parent;
    this.isFunction = isFunction;
    this.names = new Set();
  }
  functionScope() {
    let scope = this;
    while (!scope.isFunction) scope = scope.parent;
    return scope;
  }
  has(name) {
    for (let scope = this; scope; scope = scope.parent) {
      if (scope.names.has(name)) return true;
    }
    return false;
  }
}

function patternNames(node, out = []) {
  if (!node) return out;
  switch (node.type) {
    case "Identifier":
      out.push(node.name);
      break;
    case "ObjectPattern":
      for (const p of node.properties) patternNames(p.type === "RestElement" ? p.argument : p.value, out);
      break;
    case "ArrayPattern":
      for (const e of node.elements) patternNames(e, out);
      break;
    case "RestElement":
      patternNames(node.argument, out);
      break;
    case "AssignmentPattern":
      patternNames(node.left, out);
      break;
  }
  return out;
}

const FUNCTIONS = new Set(["FunctionDeclaration", "FunctionExpression", "ArrowFunctionExpression"]);

// `var` reaches the whole function: it is declared before its body is
// read. A function declared directly in the body is too (declareBlock); one
// declared inside a block (Annex B hoisting) is not taken as provided, since
// it is usually a fallback defined only when the engine lacks the name
// (yt-dlp's own structuredClone), and the engine is what is asked about.
function hoist(node, scope) {
  if (!node || typeof node.type !== "string") return;
  if (FUNCTIONS.has(node.type)) return;
  if (node.type === "ClassDeclaration" || node.type === "ClassExpression") return;
  if (node.type === "VariableDeclaration" && node.kind === "var") {
    for (const d of node.declarations) for (const n of patternNames(d.id)) scope.names.add(n);
  }
  for (const key of Object.keys(node)) {
    if (key === "type" || key === "start" || key === "end" || key === "loc") continue;
    const value = node[key];
    if (Array.isArray(value)) for (const v of value) hoist(v, scope);
    else if (value && typeof value.type === "string") hoist(value, scope);
  }
}

// `let`, `const`, classes and function declarations directly in a block.
function declareBlock(statements, scope) {
  for (const s of statements) {
    const node = s.type === "ExportNamedDeclaration" || s.type === "ExportDefaultDeclaration" ? s.declaration : s;
    if (!node) continue;
    if (node.type === "VariableDeclaration" && node.kind !== "var") {
      for (const d of node.declarations) for (const n of patternNames(d.id)) scope.names.add(n);
    } else if ((node.type === "ClassDeclaration" || node.type === "FunctionDeclaration") && node.id) {
      scope.names.add(node.id.name);
    } else if (node.type === "ImportDeclaration") {
      for (const sp of node.specifiers) scope.names.add(sp.local.name);
    }
  }
}

// Walking ------------------------------------------------------------------

function analyse(program, uses, file) {
  const note = (map, key) => {
    const entry = Object.hasOwn(map, key) ? map[key] : (map[key] = { files: [], guarded: true });
    if (!entry.files.includes(file)) entry.files.push(file);
    return entry;
  };

  function reference(name, scope, guarded) {
    if (scope.has(name)) return false;
    const entry = note(uses.globals, name);
    if (!guarded) entry.guarded = false;
    return true;
  }

  function visit(node, scope, parent) {
    if (!node || typeof node.type !== "string") return;
    switch (node.type) {
      case "Program": {
        const s = new Scope(scope, true);
        hoist(node, s);
        declareBlock(node.body, s);
        for (const b of node.body) visit(b, s, node);
        return;
      }
      case "FunctionDeclaration":
      case "FunctionExpression":
      case "ArrowFunctionExpression": {
        let outer = scope;
        if (node.type === "FunctionExpression" && node.id) {
          outer = new Scope(scope, false);
          outer.names.add(node.id.name);
        }
        const s = new Scope(outer, true);
        if (node.type !== "ArrowFunctionExpression") s.names.add("arguments");
        for (const p of node.params) for (const n of patternNames(p)) s.names.add(n);
        for (const p of node.params) visitPattern(p, s);
        if (node.body.type === "BlockStatement") {
          hoist(node.body, s);
          declareBlock(node.body.body, s);
          for (const b of node.body.body) visit(b, s, node.body);
        } else {
          visit(node.body, s, node);
        }
        return;
      }
      case "ClassDeclaration":
      case "ClassExpression": {
        const s = new Scope(scope, false);
        if (node.id) s.names.add(node.id.name);
        visit(node.superClass, scope, node);
        for (const m of node.body.body) {
          if (m.computed) visit(m.key, s, m);
          else if (m.key?.type === "Identifier" || m.key?.type === "PrivateIdentifier") note(uses.members, m.key.name);
          if (m.type === "StaticBlock") {
            const b = new Scope(s, true);
            hoist(m, b);
            declareBlock(m.body, b);
            for (const x of m.body) visit(x, b, m);
          } else {
            visit(m.value, s, m);
          }
        }
        return;
      }
      case "BlockStatement":
      case "StaticBlock": {
        const s = new Scope(scope, false);
        declareBlock(node.body, s);
        for (const b of node.body) visit(b, s, node);
        return;
      }
      case "SwitchStatement": {
        visit(node.discriminant, scope, node);
        const s = new Scope(scope, false);
        for (const c of node.cases) declareBlock(c.consequent, s);
        for (const c of node.cases) {
          visit(c.test, s, c);
          for (const b of c.consequent) visit(b, s, c);
        }
        return;
      }
      case "ForStatement":
      case "ForInStatement":
      case "ForOfStatement": {
        const s = new Scope(scope, false);
        const head = node.init ?? node.left;
        if (head?.type === "VariableDeclaration" && head.kind !== "var") {
          for (const d of head.declarations) for (const n of patternNames(d.id)) s.names.add(n);
        }
        for (const key of ["init", "left", "test", "update", "right", "body"]) visit(node[key], s, node);
        return;
      }
      case "CatchClause": {
        const s = new Scope(scope, false);
        for (const n of patternNames(node.param)) s.names.add(n);
        visitPattern(node.param, s);
        visit(node.body, s, node);
        return;
      }
      case "VariableDeclarator":
        visitPattern(node.id, scope);
        visit(node.init, scope, node);
        return;
      case "Identifier":
        reference(node.name, scope, parent?.type === "UnaryExpression" && parent.operator === "typeof");
        return;
      case "MemberExpression": {
        visit(node.object, scope, node);
        if (node.computed) {
          visit(node.property, scope, node);
          if (node.property.type === "Literal" && typeof node.property.value === "string") {
            member(node, node.property.value, scope);
          }
        } else if (node.property.type === "Identifier") {
          member(node, node.property.name, scope);
        }
        return;
      }
      case "Property":
        if (node.computed) visit(node.key, scope, node);
        visit(node.value, scope, node);
        return;
      case "PropertyDefinition":
      case "MethodDefinition":
        if (node.computed) visit(node.key, scope, node);
        visit(node.value, scope, node);
        return;
      case "LabeledStatement":
        visit(node.body, scope, node);
        return;
      case "BreakStatement":
      case "ContinueStatement":
      case "MetaProperty":
        return;
      case "AssignmentExpression":
        visitPattern(node.left, scope);
        visit(node.right, scope, node);
        return;
      case "ImportDeclaration":
      case "ExportAllDeclaration":
        return;
      case "ExportNamedDeclaration":
        visit(node.declaration, scope, node);
        return;
    }
    for (const key of Object.keys(node)) {
      if (key === "type" || key === "start" || key === "end" || key === "loc" || key === "range") continue;
      const value = node[key];
      if (Array.isArray(value)) for (const v of value) visit(v, scope, node);
      else if (value && typeof value.type === "string") visit(value, scope, node);
    }
  }

  // Assignment targets and binding patterns: only default values and
  // computed keys are read; a bare name assigned is still a global use.
  function visitPattern(node, scope) {
    if (!node) return;
    switch (node.type) {
      case "Identifier":
        reference(node.name, scope, false);
        return;
      case "ObjectPattern":
        for (const p of node.properties) {
          if (p.type === "RestElement") visitPattern(p.argument, scope);
          else {
            if (p.computed) visit(p.key, scope, p);
            visitPattern(p.value, scope);
          }
        }
        return;
      case "ArrayPattern":
        for (const e of node.elements) visitPattern(e, scope);
        return;
      case "RestElement":
        visitPattern(node.argument, scope);
        return;
      case "AssignmentPattern":
        visitPattern(node.left, scope);
        visit(node.right, scope, node);
        return;
      default:
        visit(node, scope, null);
    }
  }

  function member(node, name, scope) {
    note(uses.members, name);
    if (node.object.type === "Identifier" && !scope.has(node.object.name)) {
      note(uses.statics, `${node.object.name}.${name}`);
    }
  }

  visit(program, null, null);
}

function uses(libFile, sources) {
  const parse = parser(libFile);
  const out = { globals: Object.create(null), statics: Object.create(null), members: Object.create(null) };
  for (const arg of sources) {
    const at = arg.indexOf("=");
    const name = arg.slice(0, at);
    const code = readFileSync(arg.slice(at + 1), "utf8");
    let program;
    try {
      program = parse(code, { next: true, module: false, ranges: false });
    } catch {
      program = parse(code, { next: true, module: true, ranges: false });
    }
    analyse(program, out, name);
  }
  return out;
}

// The probe ----------------------------------------------------------------

function probe(usesFile) {
  const used = JSON.parse(readFileSync(usesFile, "utf8"));
  const data = JSON.stringify({
    globals: Object.keys(used.globals),
    statics: Object.keys(used.statics),
    members: Object.keys(used.members),
  });
  // Every built-in object with a prototype (Array, Map, Iterator, ...) and
  // every namespace (Math, JSON, Reflect, ...) the engine has is asked
  // about every property name the code uses.
  return `(function () {
  var used = ${data};
  var g = typeof globalThis !== 'undefined' ? globalThis : this;
  var has = function (o, k) { try { return o != null && k in Object(o); } catch (e) { return false; } };
  var out = { globals: {}, statics: {}, prototypes: {} };
  used.globals.forEach(function (n) { out.globals[n] = has(g, n); });
  used.statics.forEach(function (s) {
    var at = s.indexOf('.'), o = s.slice(0, at), k = s.slice(at + 1);
    if (has(g, o)) out.statics[s] = has(g[o], k);
  });
  var owners = {};
  Object.getOwnPropertyNames(g).forEach(function (n) {
    if (!/^[A-Z]/.test(n)) return;
    var v; try { v = g[n]; } catch (e) { return; }
    if (typeof v === 'function' && v.prototype && typeof v.prototype === 'object') owners[n + '.prototype'] = v.prototype;
  });
  try { owners['Iterator.prototype'] = owners['Iterator.prototype'] || Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())); } catch (e) {}
  try { owners['TypedArray.prototype'] = Object.getPrototypeOf(Uint8Array.prototype); } catch (e) {}
  Object.keys(owners).forEach(function (o) {
    var found = [];
    used.members.forEach(function (k) {
      if (Object.prototype.hasOwnProperty.call(owners[o], k)) found.push(k);
    });
    out.prototypes[o] = found;
  });
  console.log(JSON.stringify(out));
})();
`;
}

// Tracing ------------------------------------------------------------------

// Reading the code says what it may use, not what it needs: the player
// keeps much it never runs while answering, and tests for some things
// before using them. [script] (the solver as yt-dlp hands it over,
// answering real challenges) runs in a fresh context whose candidates note
// when they are read (trace), or are taken away first (without), which
// shows whether the answers still come out the same without them.
function owner(name) {
  if (name === "globalThis") return globalThis;
  if (name === "Iterator.prototype") {
    return globalThis.Iterator?.prototype ?? Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));
  }
  if (name === "TypedArray.prototype") return Object.getPrototypeOf(Uint8Array.prototype);
  return name.endsWith(".prototype") ? globalThis[name.slice(0, -10)]?.prototype : globalThis[name];
}

function without(removeFile, scriptFile) {
  const remove = JSON.parse(readFileSync(removeFile, "utf8"));
  const sandbox = context();
  const printed = [];
  sandbox.__print = (line) => printed.push(String(line));
  vm.runInContext(
    `globalThis.console = { log: (...a) => __print(a.join(" ")), error() {}, warn() {}, info() {}, debug() {} };
     const owner = ${owner.toString()};
     for (const [o, names] of Object.entries(${JSON.stringify(remove)})) {
       const target = owner(o);
       if (target) for (const n of names) delete target[n];
     }`,
    sandbox,
  );
  try {
    vm.runInContext(readFileSync(scriptFile, "utf8"), sandbox, { timeout: 180_000 });
  } catch (e) {
    return { error: String(e?.stack ?? e).slice(0, 500) };
  }
  const answer = printed.find((line) => line.startsWith("{"));
  if (!answer) return { error: "no answer" };
  const parsed = JSON.parse(answer);
  return parsed.type === "result" ? { responses: parsed.responses } : { error: answer.slice(0, 500) };
}

function trace(candidatesFile, scriptFile) {
  const candidates = JSON.parse(readFileSync(candidatesFile, "utf8"));
  const sandbox = context();
  const printed = [];
  sandbox.__print = (line) => printed.push(String(line));
  sandbox.__called = new Set();
  vm.runInContext(
    `globalThis.console = { log: (...a) => __print(a.join(" ")), error() {}, warn() {}, info() {}, debug() {} };
     (${wrap.toString()})(${JSON.stringify(candidates)});`,
    sandbox,
  );
  vm.runInContext(readFileSync(scriptFile, "utf8"), sandbox, { timeout: 180_000 });
  const answer = printed.find((line) => line.startsWith("{"));
  if (!answer || JSON.parse(answer).type !== "result") {
    throw new Error(`the solver did not answer in Node: ${printed.join("\n").slice(0, 500)}`);
  }
  return { called: [...sandbox.__called].sort(), answer: JSON.parse(answer) };
}

// Runs inside the traced context. [candidates] maps an owner to names on
// it: "globalThis" for globals, "Object" for statics like Object.groupBy,
// "Array.prototype" for methods. Each becomes an accessor that notes a
// read and gives the real value, so only what the solver touches counts.
function wrap(candidates) {
  const owners = {
    globalThis: () => globalThis,
    "Iterator.prototype": () =>
      globalThis.Iterator?.prototype ?? Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())),
    "TypedArray.prototype": () => Object.getPrototypeOf(Uint8Array.prototype),
  };
  for (const [owner, names] of Object.entries(candidates)) {
    const target =
      owners[owner]?.() ??
      (owner.endsWith(".prototype") ? globalThis[owner.slice(0, -10)]?.prototype : globalThis[owner]);
    if (!target) continue;
    for (const name of names) {
      const d = Object.getOwnPropertyDescriptor(target, name);
      if (!d?.configurable) continue;
      const label = owner === "globalThis" ? name : `${owner}.${name}`;
      if ("value" in d) {
        let value = d.value;
        Object.defineProperty(target, name, {
          configurable: true,
          enumerable: d.enumerable,
          get() {
            __called.add(label);
            return value;
          },
          set(v) {
            value = v;
          },
        });
      } else if (d.get) {
        const getter = d.get;
        Object.defineProperty(target, name, {
          ...d,
          get() {
            __called.add(label);
            return getter.call(this);
          },
        });
      }
    }
  }
}

// A player's syntax tree nests thousands deep (long chains of `+` and `,`),
// and the reading recurses: it runs on a thread with a big stack.
import { Worker, isMainThread, workerData } from "node:worker_threads";

const [mode, ...args] = isMainThread ? process.argv.slice(2) : workerData;
if (mode === "uses" && isMainThread) {
  const worker = new Worker(new URL(import.meta.url), {
    workerData: process.argv.slice(2),
    resourceLimits: { stackSizeMb: 512 },
    stdout: false,
  });
  worker.on("error", (e) => {
    console.error(e?.stack ?? e);
    process.exitCode = 1;
  });
} else if (mode === "uses") {
  process.stdout.write(JSON.stringify(uses(args[0], args.slice(1)), null, 1));
} else if (mode === "probe") {
  process.stdout.write(probe(args[0]));
} else if (mode === "trace") {
  process.stdout.write(JSON.stringify(trace(args[0], args[1])));
} else if (mode === "without") {
  process.stdout.write(JSON.stringify(without(args[0], args[1])));
} else {
  console.error("usage: gaps.mjs uses <lib> <name>=<file> ... | probe <uses.json> | trace|without <candidates.json> <script>");
  process.exit(2);
}
