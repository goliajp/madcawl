"""The Rust glue tools/gen-bindings.py writes for each member: a function
generic over the engine that converts `this` and calls the member's
implementation, and the C-ABI shell its table holds; the index getter,
length and named getter of an interface with an indexed getter, and the
named getter, setter, deleter and names of a named property map; and the
IDL types and effects in the signature of each table entry."""
import re
import sys

KEYWORDS = {'type', 'async', 'match', 'move', 'ref', 'loop', 'fn', 'use', 'mod', 'impl', 'self', 'super', 'where', 'as'}


# initials HTML's interface names run into the next word, as one word
RUN_TOGETHER = {'IFrame': 'Iframe', 'UList': 'Ulist', 'OList': 'Olist', 'DList': 'Dlist', 'LI': 'Li', 'BR': 'Br',
                'HR': 'Hr'}


def snake(name):
    for k, v in RUN_TOGETHER.items():
        if name.startswith('HTML' + k):
            name = 'HTML' + v + name[4 + len(k):]
    name = re.sub(r'(?<=[A-Z])([A-Z])(?=[a-z])', r'_\1', name)
    return re.sub(r'(?<=[a-z0-9])([A-Z])', r'_\1', name).lower()


def ident(name):
    s = snake(name)
    return 'r#' + s if s in KEYWORDS else s


def glue(fn, iface, body, kind, uses_args=True, member=None):
    """`member` names the member in the TypeError a wrong `this` throws."""
    head = {
        'ctor': f'fn {fn}<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, {"args" if uses_args else "_args"}: &[E::Value]) -> Owned<E::Value> {{',
        'op': f'fn {fn}<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, {"args" if uses_args else "_args"}: &[E::Value]) -> Owned<E::Value> {{',
        'get': f'fn {fn}<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {{',
        'set': f'fn {fn}<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {{',
    }[kind]
    lines = [head, '    cv::run(e, h, |e, h| {']
    if kind != 'ctor':
        kind_of = 'side' if iface['side'] else 'target' if iface['targets'] else 'node'
        lines.append(f"        let this = cv::this_{kind_of}(e, h, this, &{iface['name']}Class::<E>::DEF, \"{member}\")?;")
    lines += ['        ' + b for b in body]
    lines += ['    })', '}', '']
    call = {
        'ctor': f'shell::op(ctx, this, argv, argc, {fn}::<E>)', 'op': f'shell::op(ctx, this, argv, argc, {fn}::<E>)',
        'get': f'shell::get(ctx, this, {fn}::<E>)',
        'set': f'shell::set(ctx, this, argv, argc, {fn}::<E>)',
    }[kind]
    words = '_: *const u64, _: usize' if kind == 'get' else 'argv: *const u64, argc: usize'
    lines += ['// SAFETY: called as the host function of its table entry',
              f'unsafe extern "C" fn {fn}_abi<E: Engine>(ctx: *mut Ctx, this: u64, {words}) -> u64 {{ unsafe {{ {call} }} }}',
              '']
    return lines


STRINGS = ('DOMString', 'DOMString?', '[Atom] DOMString', '[LegacyNullToEmptyString] DOMString', 'USVString', 'USVString?')
# list types: a collection the implementation gives as its side object,
# and the sequences, made arrays
LISTS = ('NodeList', 'HTMLCollection', 'sequence<EventTarget>', 'sequence<DOMString>')


def idl_type(t, names):
    if t in STRINGS:
        return 'NullableString' if t.endswith('?') else 'String'
    if t in ('undefined', 'boolean', 'any'):
        return t.capitalize()
    if t.removeprefix('[EnforceRange] ') in ('unsigned short', 'short', 'unsigned long', 'long', 'unsigned long long', 'double', 'unrestricted double',
                                             'DOMHighResTimeStamp'):
        return 'Number'
    if t in ('EventListener?', 'EventHandler'):
        return 'Callback'
    if t.rstrip('?') in names:
        return 'NullableObject' if t.endswith('?') else 'Object'
    if t in LISTS:
        return 'Object'
    sys.exit(f'unsupported IDL type: {t}')


def effects(bits):
    if not bits:
        return 'Effects::NONE'
    out = 'Effects::' + bits[0]
    for b in bits[1:]:
        out += f'.with(Effects::{b})'
    return out


def setter_effects(a):
    bits = ['THROWS', 'WRITES']
    if a['type'] in STRINGS or a['flags'] & {'CEReactions', 'RunsScript'}:
        bits.insert(0, 'RUNS_SCRIPT')
    return effects(bits)


def op_sig(o, names):
    bits = []
    runs = o['flags'] & {'CEReactions', 'RunsScript'}
    if any(a['type'] in STRINGS for a in o['args']) or runs:
        bits.append('RUNS_SCRIPT')
    if o['args'] or o['flags'] & {'NewObject', 'Throws'}:
        bits.append('THROWS')
    if 'NewObject' in o['flags']:
        bits.append('NEW_OBJECT')
    if runs:
        bits.append('WRITES')
    args = ', '.join(f"IdlType::{idl_type(a['type'], names)}" for a in o['args'])
    return (f"Signature {{ args: &[{args}], result: IdlType::{idl_type(o['ret'], names)}, "
            f"effects: {effects(bits)} }}")


def interceptors(i, m):
    """The INTERCEPTORS table of an interface with an indexed getter, or
    with a named getter, setter and deleter (a named property map)."""
    if not (i['getter'] or i['named']):
        return []
    named = f"Some(unsafe {{ Bound::named({m}_named_abi::<E>) }})" if i['named'] else 'None'
    names = f"Some(unsafe {{ Bound::names({m}_names_abi::<E>) }})" if i['named'] else 'None'
    out = ['', '    // SAFETY: as for DEF', '    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {']
    if i['getter']:
        out += [f'        index: Some(unsafe {{ Bound::index({m}_index_abi::<E>) }}),',
                f'        length: Some(unsafe {{ Bound::length({m}_count_abi::<E>) }}),',
                f'        named: {named},', f'        names: {names},', f"        iterable: {'true' if i['iterable'] else 'false'},", '        map: None,']
    else:
        if not (i['named_setter'] and i['named_deleter']):
            sys.exit(f"{i['name']}: a named getter without an indexed one needs a setter and a deleter")
        out += ['        index: None,', '        length: None,', f'        named: {named},', '        names: None,', '        iterable: false,',
                '        map: Some(NamedMap {',
                f'            set: unsafe {{ Bound::named_set({m}_named_set_abi::<E>) }},',
                f'            delete: unsafe {{ Bound::named_delete({m}_named_delete_abi::<E>) }},',
                f'            names: unsafe {{ Bound::names({m}_names_abi::<E>) }},',
                f"            override_builtins: {'true' if i['override'] else 'false'},", '        }),']
    return out + ['    };']


def interceptor_glue(i, m):
    if not i['getter']:
        return named_glue(i, m) + map_glue(i, m)
    n, item = i['name'], ident(i['getter']['name'])
    if not any(a['name'] == 'length' for a in i['attrs']):
        sys.exit(f'{n}: an indexed getter needs a length attribute')
    return [
        f'fn {m}_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {{',
        '    cv::run(e, h, |e, h| {',
        f'        let this = cv::this_side(e, h, this, &{n}Class::<E>::DEF, "{n} index getter")?;',
        f'        impls::{m}::{item}(e, h, this, index).map(lists::OrAbsent)',
        '    })', '}', '',
        '// SAFETY: called as the index getter of its table',
        f'unsafe extern "C" fn {m}_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 {{ unsafe {{ shell::index(ctx, this, index, {m}_index::<E>) }} }}',
        '',
        f'fn {m}_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {{',
        f'    lists::count(e, h, this, &{n}Class::<E>::DEF, impls::{m}::length)', '}', '',
        '// SAFETY: called as the length of its table',
        f'unsafe extern "C" fn {m}_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 {{ unsafe {{ shell::count(ctx, this, {m}_count::<E>) }} }}',
        ''] + (named_glue(i, m) + names_glue(i, m) if i['named'] else [])


def named_glue(i, m):
    n, named = i['name'], ident(i['named']['name'])
    return [
        f'fn {m}_named<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {{',
        '    cv::run(e, h, |e, h| {',
        f'        let this = cv::this_side(e, h, this, &{n}Class::<E>::DEF, "{n} named getter")?;',
        '        let name = e.as_string(name).expect("a property name");',
        f'        impls::{m}::{named}(e, h, this, name).map(lists::OrAbsent)',
        '    })', '}', '',
        '// SAFETY: called as the named getter of its table',
        f'unsafe extern "C" fn {m}_named_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 {{ unsafe {{ shell::named(ctx, this, name, {m}_named::<E>) }} }}',
        '']


def map_glue(i, m):
    """The setter, deleter and names of a named property map: the
    implementation's named_set, named_delete and supported_names."""
    n = i['name']
    this = lambda what: f'        let this = cv::this_side(e, h, this, &{n}Class::<E>::DEF, "{n} named {what}")?;'
    name = '        let name = e.as_string(name).expect("a property name");'
    value = i['named_setter']['args'][1]['type']
    if value != 'DOMString':
        sys.exit(f'{n}: a named setter takes a DOMString value')
    return [
        f'fn {m}_named_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value, value: E::Value) -> Owned<E::Value> {{',
        '    cv::run(e, h, |e, h| {', this('setter'), name, '        let value = cv::dom_string(e, h, value)?;',
        f'        impls::{m}::named_set(e, h, this, name, value)', '    })', '}', '',
        '// SAFETY: called as the named setter of its table',
        f'unsafe extern "C" fn {m}_named_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64, value: u64) -> u64 {{ unsafe {{ shell::named_set(ctx, this, name, value, {m}_named_set::<E>) }} }}',
        '',
        f'fn {m}_named_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {{',
        '    cv::run(e, h, |e, h| {', this('deleter'), name, f'        impls::{m}::named_delete(e, h, this, name)', '    })', '}', '',
        '// SAFETY: called as the named deleter of its table',
        f'unsafe extern "C" fn {m}_named_delete_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 {{ unsafe {{ shell::named(ctx, this, name, {m}_named_delete::<E>) }} }}',
        ''] + names_glue(i, m)


def names_glue(i, m):
    """The supported property names: the implementation's supported_names."""
    n = i['name']
    return [
        f'fn {m}_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {{',
        '    cv::run(e, h, |e, h| {', f'        let this = cv::this_side(e, h, this, &{n}Class::<E>::DEF, "{n} named property names")?;',
        f'        impls::{m}::supported_names(e, h, this)', '    })', '}', '',
        '// SAFETY: called as the names of its table',
        f'unsafe extern "C" fn {m}_names_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u64 {{ unsafe {{ shell::get(ctx, this, {m}_names::<E>) }} }}',
        '']


def forward(ifaces):
    """Give each `[PutForwards=x]` attribute the type its setter converts
    to: that of attribute `x` of the interface it returns."""
    by_name = {i['name']: i for i in ifaces}
    for i in ifaces:
        for a in i['attrs']:
            if a['forwards']:
                target = next(t for t in by_name[a['type'].rstrip('?')]['attrs'] if t['name'] == a['forwards'])
                a['set_type'] = target['type']


def merge_partials(ifaces):
    """A partial interface's members, put on the interface of its name."""
    by_name = {i['name']: i for i in ifaces if not i['partial']}
    for p in (i for i in ifaces if i['partial']):
        if p['name'] not in by_name:
            sys.exit(f"partial interface {p['name']}: no such interface")
        for k in ('consts', 'attrs', 'ops', 'statics'):
            by_name[p['name']][k] += p[k]
    return [i for i in ifaces if not i['partial']]
