(function (hostImport) {
"use strict";
// what the module functions hand over, by module index, and the namespace objects
const recs = [], spaces = [];
const define = Object.defineProperty, create = Object.create, close = Object.preventExtensions;
const generators = Object.getPrototypeOf(function* () {});
const apply = Reflect.apply, step = generators.prototype.next, Generator = generators.constructor;
const tag = Symbol.toStringTag, Syntax = SyntaxError;
function push(r) {
  const s = r.subs;
  for (let j = 0; j < s.length; j += 2) {
    // a binding still in its temporal dead zone is set later
    try { s[j](r.g[s[j + 1]]()); } catch (x) {}
  }
}
// a default export with no name of its own is named "default"
function named(f) {
  if (typeof f === "function" && f.name === "__madcawl_d") define(f, "name", { value: "default" });
}
return function (op, i, a, b, c, d) {
  switch (op) {
  case 0: {
    // module i from compiled function a, of URL b, reading its imports through a with object when c
    const w = c ? create(null) : null;
    const meta = create(null);
    meta.url = b;
    const r = { g: null, s: null, it: null, subs: [], w: w };
    const m = { l(g, s) { r.g = g; r.s = s; }, meta: meta, i: (spec) => hostImport(spec, i), n: named };
    recs[i] = r;
    r.it = (c ? a(w) : a)(m);
    apply(step, r.it, []);
    return;
  }
  case 1: {
    // import slot a of module i, named d: getter c of module b, or b's namespace when c < 0
    const r = recs[i];
    const get = c < 0 ? () => spaces[b] : recs[b].g[c];
    if (r.w) {
      define(r.w, d, { get: get });
      return;
    }
    try { r.s[a](get()); } catch (x) {}
    if (c >= 0) {
      const s = recs[b].subs;
      s[s.length] = r.s[a];
      s[s.length] = c;
    }
    return;
  }
  case 2: {
    // evaluate module i, then set what its importers copied
    const r = recs[i];
    apply(step, r.it, []);
    push(r);
    return;
  }
  case 3: {
    // the namespace of module i: names a, and in b the module and the getter (or -1) of each
    const o = create(null);
    for (let k = 0; k < a.length; k++) {
      const m = b[2 * k], g = b[2 * k + 1];
      define(o, a[k], { get: g < 0 ? () => spaces[m] : recs[m].g[g], enumerable: true });
    }
    define(o, tag, { value: "Module" });
    close(o);
    spaces[i] = o;
    return;
  }
  case 5: {
    // compile generator body a of the module of URL b on its own: it is
    // one function body or a SyntaxError. The constructor puts the body
    // on its third line, under no URL, and gives the column of its caller,
    // so the column is left unknown
    try {
      Generator("__madcawl_m", a);
    } catch (x) {
      if (x instanceof Syntax && typeof x.line === "number") {
        x.line -= 2;
        x.column = 0;
        x.sourceURL = b;
      }
      throw x;
    }
    return;
  }
  default:
    return spaces[i];
  }
};
})
