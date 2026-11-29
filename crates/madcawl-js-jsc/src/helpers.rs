//! The script helpers each realm makes once; those for windows and
//! handlers are in `window_helpers.rs`, their order in `helper_order.rs`.

/// The URL the helper scripts are compiled with, so that a frame or an
/// error of theirs is told from the page's; `HELPERS` spells it too.
pub(crate) const HELPERS_URL: &str = "madcawl:helpers";

// Page script runs in the realm and may replace any global or
// prototype member: everything the helpers use is taken when the realm
// is made, before any page script, and called through `apply`; their
// descriptors and arrays have no prototype to intercept a lookup. The
// helpers are strict, so that page code they call finds none of them as
// its `caller`. `WINDOW_HELPERS` follows the same rules.
pub(crate) const HELPERS: &str = r#"(function () {
  'use strict';
  const dp = Object.defineProperty;
  const apply = Reflect.apply;
  const bind = Function.prototype.bind;
  const create = Object.create;
  const put = (a, i, v) => { dp(a, i, ({ __proto__: null, value: v, writable: true, enumerable: true, configurable: true })); };
  const named = (f, n, l) => {
    dp(f, 'name', ({ __proto__: null, value: n, configurable: true }));
    dp(f, 'length', ({ __proto__: null, value: l, configurable: true }));
  };
  const errors = [TypeError, RangeError, SyntaxError, ReferenceError];
  const errorProtos = [Error, EvalError, RangeError, ReferenceError, SyntaxError, TypeError, URIError, AggregateError]
    .map((c) => c.prototype);
  const builtinError = (p) => {
    for (let i = 0; i < errorProtos.length; i++) if (errorProtos[i] === p) return true;
    return false;
  };
  const isError = Error.isError;
  const hasOwn = Object.hasOwn;
  const frozen = Object.isFrozen;
  const slice = String.prototype.slice;
  const AP = Array.prototype;
  const iterating = [['entries', AP.entries], ['keys', AP.keys], ['values', AP.values], ['forEach', AP.forEach]];
  const iterator = Symbol.iterator;
  const then = Promise.prototype.then;
  const resolved = Promise.resolve();
  // `then` reads the promise's constructor for its species: an own
  // undefined one gives the original Promise whatever the page did
  dp(resolved, 'constructor', ({ __proto__: null, value: undefined }));
  const WR = WeakRef;
  const deref = WR.prototype.deref;
  const S = Set;
  const setAdd = S.prototype.add;
  const setDelete = S.prototype.delete;
  const WM = WeakMap;
  const wmGet = WM.prototype.get;
  const wmSet = WM.prototype.set;
  const wmDelete = WM.prototype.delete;
  const R = { __proto__: null, get: Reflect.get, set: Reflect.set, gopd: Reflect.getOwnPropertyDescriptor,
    define: Reflect.defineProperty, proto: Reflect.getPrototypeOf, setProto: Reflect.setPrototypeOf };
  // each placed wrapper to its tree's group, which holds every wrapper
  // of the tree: one held keeps all, and none held lets all go
  const groupOf = new WM();
  const join = (g, w) => {
    const old = apply(wmGet, groupOf, [w]);
    if (old === g) return;
    if (old) apply(setDelete, old, [w]);
    apply(setAdd, g, [w]);
    apply(wmSet, groupOf, [w, g]);
  };
  const indexOf = String.prototype.indexOf;
  const lastIndexOf = String.prototype.lastIndexOf;
  const isInteger = Number.isInteger;
  const remove = Reflect.deleteProperty;
  const keep = (x, k, v) => { dp(x, k, ({ __proto__: null, value: v, writable: true, configurable: true })); };
  const ours = (f) => apply(indexOf, f, ['@madcawl:helpers:']) >= 0;
  // an error the host or a helper throws. Made here, it would name a
  // helper as its place: its stack leaves the helpers' frames before the
  // first other one out, and its sourceURL, line and column are those of
  // the first frame not a helper's that has a place, `name@url:line:column`
  // (none when no frame has one). A frame is split at its first '@', so a
  // function name with an '@' shows the rest of its name before the URL;
  // line and column, taken from the end, stay right
  const hostError = (k, m) => {
    const x = new errors[k](m);
    const d = R.gopd(x, 'stack');
    if (d === undefined || typeof d.value !== 'string') return x;
    let s = d.value;
    for (;;) {
      const nl = apply(indexOf, s, ['\n']);
      if (!ours(nl < 0 ? s : apply(slice, s, [0, nl]))) break;
      s = nl < 0 ? '' : apply(slice, s, [nl + 1]);
    }
    keep(x, 'stack', s);
    remove(x, 'sourceURL');
    remove(x, 'line');
    remove(x, 'column');
    for (let at = 0; at < s.length;) {
      let end = apply(indexOf, s, ['\n', at]);
      if (end < 0) end = s.length;
      const f = apply(slice, s, [at, end]);
      at = end + 1;
      const a = apply(indexOf, f, ['@']);
      const c = apply(lastIndexOf, f, [':']);
      const l = c > 0 ? apply(lastIndexOf, f, [':', c - 1]) : -1;
      if (a < 0 || l <= a || c === l + 1 || c === f.length - 1 || ours(f)) continue;
      const line = +apply(slice, f, [l + 1, c]);
      const column = +apply(slice, f, [c + 1]);
      if (!isInteger(line) || !isInteger(column)) continue;
      if (l > a + 1) keep(x, 'sourceURL', apply(slice, f, [a + 1, l]));
      keep(x, 'line', line);
      keep(x, 'column', column);
      break;
    }
    return x;
  };
  return [
    (o, n, g, s, unforgeable) => {
      named(g, 'get ' + n, 0);
      if (s) named(s, 'set ' + n, 1);
      dp(o, n, ({ __proto__: null, get: g, set: s, enumerable: true, configurable: !unforgeable }));
    },
    (o, n, f, l) => {
      named(f, n, l);
      dp(o, n, ({ __proto__: null, value: f, writable: true, enumerable: true, configurable: true }));
    },
    (o, n, v) => { dp(o, n, ({ __proto__: null, value: v, enumerable: true })); },
    (i, p, n, l) => {
      dp(i, 'prototype', ({ __proto__: null, value: p, writable: false }));
      dp(p, 'constructor', ({ __proto__: null, value: i, writable: true, configurable: true }));
      named(i, n, l);
      dp(p, Symbol.toStringTag, ({ __proto__: null, value: n, configurable: true }));
    },
    hostError,
    (jobs) => { for (let i = 0; i < jobs.length; i++) apply(then, resolved, [jobs[i]]); },
    (o) => new WR(o),
    (w) => apply(deref, w, []),
    Function.prototype,
    Object.prototype,
    Function.prototype.call,
    // the group of `r`, or a new one when `r` is undefined; a `WeakRef`
    // for each wrapper whose `need` is true
    (r, ws, need) => {
      let g;
      if (r === undefined) {
        g = new S();
      } else {
        g = apply(wmGet, groupOf, [r]);
        if (!g) {
          g = new S();
          join(g, r);
        }
      }
      const out = create(null);
      let n = 0;
      for (let i = 0; i < ws.length; i++) {
        join(g, ws[i]);
        if (need[i]) put(out, n++, new WR(ws[i]));
      }
      return out;
    },
    (ws) => {
      for (let i = 0; i < ws.length; i++) {
        const w = ws[i];
        const g = apply(wmGet, groupOf, [w]);
        if (g) {
          apply(setDelete, g, [w]);
          apply(wmDelete, groupOf, [w]);
        }
      }
    },
    (rs) => {
      const out = create(null);
      for (let i = 0; i < rs.length; i++) put(out, i, apply(deref, rs[i], []));
      return out;
    },
    // the interface object of a class with a constructor, prototype
    // object `p`: `new` calls the host's constructor and gives the
    // object the prototype that `new.target` names, so a subclass gets
    // its own (Web IDL takes the interface's when that is not an
    // object); a call throws. Bound, it shows as native code, and `new`
    // on it passes the inner function as `new.target`, whose prototype
    // is `p` too. Strict, so that script `new.target` calls into (a
    // proxy's trap) finds no `caller` to read it through
    (native, p) => {
      const inner = (0, function () {
        'use strict';
        if (new.target === undefined) throw hostError(0, 'Illegal constructor');
        const o = apply(native, undefined, arguments);
        const q = new.target.prototype;
        if (q !== null && (typeof q === 'object' || typeof q === 'function') && R.proto(o) !== q) R.setProto(o, q);
        return o;
      });
      dp(inner, 'prototype', ({ __proto__: null, value: p, writable: false }));
      return apply(bind, inner, [undefined]);
    },
    Error.prototype,
    // prototype object `p` of a class with an index getter gets
    // `Array.prototype`'s iterator, and with `all` (a value iterator)
    // its entries, keys, values and forEach; one with a pair iterator
    // gets its own `entries`, `own`
    (p, all, own) => {
      const f = own === undefined ? iterating[2][1] : own;
      dp(p, iterator, ({ __proto__: null, value: f, writable: true, configurable: true }));
      for (let i = 0; all && i < 4; i++) {
        dp(p, iterating[i][0], ({ __proto__: null, value: iterating[i][1], writable: true, enumerable: true, configurable: true }));
      }
    },
    // what `x` says of itself: name, message, sourceURL, line, column,
    // stack, from own data properties only. An error object is
    // ordinary, and a proxy is none, so no getter or trap runs; the name
    // comes from the object or a builtin error prototype on its chain. A
    // string is its own message; strings are cut to `n` code units, the
    // stack to `ns`
    (x, n, ns) => {
      const cut = (v, m = n) => (typeof v !== 'string' ? undefined : v.length > m ? apply(slice, v, [0, m]) : v);
      if (typeof x === 'string') return [undefined, cut(x), undefined, 0, 0, undefined];
      if (!isError(x)) return undefined;
      const own = (o, k) => {
        const d = R.gopd(o, k);
        return d !== undefined && hasOwn(d, 'value') ? d.value : undefined;
      };
      let name = own(x, 'name');
      for (let p = R.proto(x); name === undefined && builtinError(p); p = R.proto(p)) name = own(p, 'name');
      return [cut(name), cut(own(x, 'message')), cut(own(x, 'sourceURL')), own(x, 'line'), own(x, 'column'), cut(own(x, 'stack'), ns)];
    },
    // the iterator method of an object, by the realm's own @@iterator
    (o) => o[iterator],
    // own accessors of global `g` named `names`, each standing for the
    // writable, configurable, not enumerable data property whose value
    // `make(i)` gives, and turning into it in place once read or
    // written. Once it has (or the page deleted or redefined it), the
    // accessor, if the page saved it, reads and writes the property. A
    // write through another receiver goes on as the data property's
    // would; an assignment to the bare name calls the setter with
    // undefined, not the global. When the global no longer lets it be
    // replaced (sealed, frozen, the accessor made non-configurable),
    // the accessor stays and holds the value, read-only if the global is
    // frozen, where a write fails silently even in strict code; on a
    // sealed global defineProperty with a new value throws where the
    // data property would take it
    (g, names, make) => {
      for (let i = 0; i < names.length; i++) {
        const n = names[i];
        // 0 not made, 1 the data property is there, 2 the accessor
        // stays and holds `value`
        let state = 0;
        let value;
        const ours = () => {
          const d = R.gopd(g, n);
          return d !== undefined && d.get === get ? d : undefined;
        };
        const become = (d, v) => {
          if (R.define(g, n, ({ __proto__: null, value: v, writable: true, enumerable: d.enumerable, configurable: true }))) {
            state = 1;
            return true;
          }
          return false;
        };
        const made = (d) => {
          const v = apply(make, undefined, [i]);
          if (!become(d, v)) {
            state = 2;
            value = v;
          }
          return v;
        };
        const get = () => {
          if (state === 0) {
            const d = ours();
            if (d) return made(d);
            state = 1;
          }
          return state === 1 ? R.get(g, n) : value;
        };
        const set = function (v) {
          const r = this === undefined ? g : this;
          if (state === 0) {
            const d = ours();
            if (!d) state = 1;
            else if (r === g && become(d, v)) return;
            else made(d);
          }
          if (state === 1) {
            R.set(g, n, v, r);
          } else if (!frozen(g) && r === g) {
            value = v;
          } else if (!frozen(g)) {
            R.define(r, n, ({ __proto__: null, value: v, writable: true, enumerable: true, configurable: true }));
          }
        };
        dp(g, n, ({ __proto__: null, get, set, enumerable: false, configurable: true }));
      }
    },
  ];
})()"#;
