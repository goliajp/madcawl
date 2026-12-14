// CODEGEN: tools/gen-bindings.py from crates/madcawl-bindings/idl/attr.webidl, crates/madcawl-bindings/idl/cssom.webidl, crates/madcawl-bindings/idl/dom.webidl, crates/madcawl-bindings/idl/encoding.webidl, crates/madcawl-bindings/idl/fetch.webidl, crates/madcawl-bindings/idl/file.webidl, crates/madcawl-bindings/idl/geometry.webidl, crates/madcawl-bindings/idl/html.webidl, crates/madcawl-bindings/idl/mutation.webidl, crates/madcawl-bindings/idl/observers.webidl, crates/madcawl-bindings/idl/streams.webidl, crates/madcawl-bindings/idl/url.webidl, crates/madcawl-bindings/idl/window.webidl, crates/madcawl-bindings/idl/worker.webidl, crates/madcawl-bindings/idl/xhr.webidl
//! The class tables of the bound interfaces, and the glue between
//! script values and the implementations in `impls`.

use std::marker::PhantomData;

use madcawl_js::{
    Attribute, AttributeSig, Bound, ClassDef, ClassId, Constant, Ctx, Effects, Engine, IdlType, Interceptors,
    NamedMap, Operation, Owned, Signature,
};

use crate::convert as cv;
use crate::gc::NodeOps;
use crate::host::DomHost;
use crate::impls;
use crate::lists;
use crate::shell;
use crate::side_ops::SideOps;

pub struct NamedNodeMapClass<E>(PhantomData<E>);

impl<E: Engine> NamedNodeMapClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "NamedNodeMap",
        id: ClassId(1),
        last: ClassId(1),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(named_node_map_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(named_node_map_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
            Operation { name: "getNamedItem", length: 1, call: unsafe { Bound::host_fn(named_node_map_get_named_item_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getNamedItemNS", length: 2, call: unsafe { Bound::host_fn(named_node_map_get_named_item_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setNamedItem", length: 1, call: unsafe { Bound::host_fn(named_node_map_set_named_item_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "setNamedItemNS", length: 1, call: unsafe { Bound::host_fn(named_node_map_set_named_item_ns_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeNamedItem", length: 1, call: unsafe { Bound::host_fn(named_node_map_remove_named_item_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeNamedItemNS", length: 2, call: unsafe { Bound::host_fn(named_node_map_remove_named_item_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(named_node_map_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(named_node_map_count_abi::<E>) }),
        named: Some(unsafe { Bound::named(named_node_map_named_abi::<E>) }),
        names: Some(unsafe { Bound::names(named_node_map_names_abi::<E>) }),
        iterable: false,
        map: None,
    };
}

fn named_node_map_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap index getter")?;
        impls::named_node_map::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn named_node_map_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, named_node_map_index::<E>) } }

fn named_node_map_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &NamedNodeMapClass::<E>::DEF, impls::named_node_map::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn named_node_map_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, named_node_map_count::<E>) } }

fn named_node_map_named<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap named getter")?;
        let name = e.as_string(name).expect("a property name");
        impls::named_node_map::get_named_item(e, h, this, name).map(lists::OrAbsent)
    })
}

// SAFETY: called as the named getter of its table
unsafe extern "C" fn named_node_map_named_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, named_node_map_named::<E>) } }

fn named_node_map_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap named property names")?;
        impls::named_node_map::supported_names(e, h, this)
    })
}

// SAFETY: called as the names of its table
unsafe extern "C" fn named_node_map_names_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u64 { unsafe { shell::get(ctx, this, named_node_map_names::<E>) } }

fn named_node_map_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.length getter")?;
        impls::named_node_map::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, named_node_map_get_length::<E>) } }

fn named_node_map_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::named_node_map::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_item::<E>) } }

fn named_node_map_get_named_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.getNamedItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::named_node_map::get_named_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_get_named_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_get_named_item::<E>) } }

fn named_node_map_get_named_item_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.getNamedItemNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::named_node_map::get_named_item_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_get_named_item_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_get_named_item_ns::<E>) } }

fn named_node_map_set_named_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.setNamedItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &AttrClass::<E>::DEF)?;
        impls::named_node_map::set_named_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_set_named_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_set_named_item::<E>) } }

fn named_node_map_set_named_item_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.setNamedItemNS")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &AttrClass::<E>::DEF)?;
        impls::named_node_map::set_named_item_ns(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_set_named_item_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_set_named_item_ns::<E>) } }

fn named_node_map_remove_named_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.removeNamedItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::named_node_map::remove_named_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_remove_named_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_remove_named_item::<E>) } }

fn named_node_map_remove_named_item_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NamedNodeMapClass::<E>::DEF, "NamedNodeMap.removeNamedItemNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::named_node_map::remove_named_item_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn named_node_map_remove_named_item_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, named_node_map_remove_named_item_ns::<E>) } }

pub struct CSSStyleDeclarationClass<E>(PhantomData<E>);

impl<E: Engine> CSSStyleDeclarationClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CSSStyleDeclaration",
        id: ClassId(2),
        last: ClassId(2),
        parent: None,
        attributes: &[
            Attribute { name: "cssText", get: unsafe { Bound::host_fn(css_style_declaration_get_css_text_abi::<E>) }, set: Some(unsafe { Bound::host_fn(css_style_declaration_set_css_text_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "length", get: unsafe { Bound::host_fn(css_style_declaration_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentRule", get: unsafe { Bound::host_fn(css_style_declaration_get_parent_rule_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cssFloat", get: unsafe { Bound::host_fn(css_style_declaration_get_css_float_abi::<E>) }, set: Some(unsafe { Bound::host_fn(css_style_declaration_set_css_float_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(css_style_declaration_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::String, effects: Effects::THROWS } },
            Operation { name: "getPropertyValue", length: 1, call: unsafe { Bound::host_fn(css_style_declaration_get_property_value_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::String, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getPropertyPriority", length: 1, call: unsafe { Bound::host_fn(css_style_declaration_get_property_priority_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::String, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setProperty", length: 2, call: unsafe { Bound::host_fn(css_style_declaration_set_property_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeProperty", length: 1, call: unsafe { Bound::host_fn(css_style_declaration_remove_property_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::String, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(css_style_declaration_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(css_style_declaration_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: false,
        map: None,
    };
}

fn css_style_declaration_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration index getter")?;
        impls::css_style_declaration::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn css_style_declaration_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, css_style_declaration_index::<E>) } }

fn css_style_declaration_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, impls::css_style_declaration::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn css_style_declaration_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, css_style_declaration_count::<E>) } }

fn css_style_declaration_get_css_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.cssText getter")?;
        impls::css_style_declaration::css_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_css_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_declaration_get_css_text::<E>) } }

fn css_style_declaration_set_css_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.cssText setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::css_style_declaration::set_css_text(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_set_css_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, css_style_declaration_set_css_text::<E>) } }

fn css_style_declaration_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.length getter")?;
        impls::css_style_declaration::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_declaration_get_length::<E>) } }

fn css_style_declaration_get_parent_rule<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.parentRule getter")?;
        impls::css_style_declaration::parent_rule(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_parent_rule_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_declaration_get_parent_rule::<E>) } }

fn css_style_declaration_get_css_float<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.cssFloat getter")?;
        impls::css_style_declaration::css_float(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_css_float_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_declaration_get_css_float::<E>) } }

fn css_style_declaration_set_css_float<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.cssFloat setter")?;
        let value = cv::dom_string_null_empty(e, h, value)?;
        impls::css_style_declaration::set_css_float(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_set_css_float_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, css_style_declaration_set_css_float::<E>) } }

fn css_style_declaration_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::css_style_declaration::item(e, h, this, a0).map(cv::or_empty)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_style_declaration_item::<E>) } }

fn css_style_declaration_get_property_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.getPropertyValue")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::css_style_declaration::get_property_value(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_property_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_style_declaration_get_property_value::<E>) } }

fn css_style_declaration_get_property_priority<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.getPropertyPriority")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::css_style_declaration::get_property_priority(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_get_property_priority_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_style_declaration_get_property_priority::<E>) } }

fn css_style_declaration_set_property<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.setProperty")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string_null_empty(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string_null_empty_or(e, h, cv::arg::<E>(args, 2), b"")?;
        impls::css_style_declaration::set_property(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_set_property_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_style_declaration_set_property::<E>) } }

fn css_style_declaration_remove_property<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleDeclarationClass::<E>::DEF, "CSSStyleDeclaration.removeProperty")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::css_style_declaration::remove_property(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_declaration_remove_property_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_style_declaration_remove_property::<E>) } }

pub struct StyleSheetListClass<E>(PhantomData<E>);

impl<E: Engine> StyleSheetListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "StyleSheetList",
        id: ClassId(3),
        last: ClassId(3),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(style_sheet_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(style_sheet_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(style_sheet_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(style_sheet_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: false,
        map: None,
    };
}

fn style_sheet_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetListClass::<E>::DEF, "StyleSheetList index getter")?;
        impls::style_sheet_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn style_sheet_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, style_sheet_list_index::<E>) } }

fn style_sheet_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &StyleSheetListClass::<E>::DEF, impls::style_sheet_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn style_sheet_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, style_sheet_list_count::<E>) } }

fn style_sheet_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetListClass::<E>::DEF, "StyleSheetList.length getter")?;
        impls::style_sheet_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_list_get_length::<E>) } }

fn style_sheet_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetListClass::<E>::DEF, "StyleSheetList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::style_sheet_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, style_sheet_list_item::<E>) } }

pub struct StyleSheetClass<E>(PhantomData<E>);

impl<E: Engine> StyleSheetClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "StyleSheet",
        id: ClassId(4),
        last: ClassId(5),
        parent: None,
        attributes: &[
            Attribute { name: "type", get: unsafe { Bound::host_fn(style_sheet_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "href", get: unsafe { Bound::host_fn(style_sheet_get_href_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ownerNode", get: unsafe { Bound::host_fn(style_sheet_get_owner_node_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentStyleSheet", get: unsafe { Bound::host_fn(style_sheet_get_parent_style_sheet_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "title", get: unsafe { Bound::host_fn(style_sheet_get_title_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "media", get: unsafe { Bound::host_fn(style_sheet_get_media_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "disabled", get: unsafe { Bound::host_fn(style_sheet_get_disabled_abi::<E>) }, set: Some(unsafe { Bound::host_fn(style_sheet_set_disabled_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn style_sheet_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.type getter")?;
        impls::style_sheet::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_type::<E>) } }

fn style_sheet_get_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.href getter")?;
        impls::style_sheet::href(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_href::<E>) } }

fn style_sheet_get_owner_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.ownerNode getter")?;
        impls::style_sheet::owner_node(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_owner_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_owner_node::<E>) } }

fn style_sheet_get_parent_style_sheet<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.parentStyleSheet getter")?;
        impls::style_sheet::parent_style_sheet(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_parent_style_sheet_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_parent_style_sheet::<E>) } }

fn style_sheet_get_title<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.title getter")?;
        impls::style_sheet::title(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_title_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_title::<E>) } }

fn style_sheet_get_media<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.media getter")?;
        impls::style_sheet::media(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_media_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_media::<E>) } }

fn style_sheet_get_disabled<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.disabled getter")?;
        impls::style_sheet::disabled(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_get_disabled_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, style_sheet_get_disabled::<E>) } }

fn style_sheet_set_disabled<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StyleSheetClass::<E>::DEF, "StyleSheet.disabled setter")?;
        let value = e.to_boolean(value);
        impls::style_sheet::set_disabled(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn style_sheet_set_disabled_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, style_sheet_set_disabled::<E>) } }

pub struct CSSStyleSheetClass<E>(PhantomData<E>);

impl<E: Engine> CSSStyleSheetClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CSSStyleSheet",
        id: ClassId(5),
        last: ClassId(5),
        parent: Some(&StyleSheetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "ownerRule", get: unsafe { Bound::host_fn(css_style_sheet_get_owner_rule_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cssRules", get: unsafe { Bound::host_fn(css_style_sheet_get_css_rules_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn css_style_sheet_get_owner_rule<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleSheetClass::<E>::DEF, "CSSStyleSheet.ownerRule getter")?;
        impls::css_style_sheet::owner_rule(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_sheet_get_owner_rule_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_sheet_get_owner_rule::<E>) } }

fn css_style_sheet_get_css_rules<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleSheetClass::<E>::DEF, "CSSStyleSheet.cssRules getter")?;
        impls::css_style_sheet::css_rules(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_sheet_get_css_rules_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_sheet_get_css_rules::<E>) } }

pub struct MediaListClass<E>(PhantomData<E>);

impl<E: Engine> MediaListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MediaList",
        id: ClassId(6),
        last: ClassId(6),
        parent: None,
        attributes: &[
            Attribute { name: "mediaText", get: unsafe { Bound::host_fn(media_list_get_media_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "length", get: unsafe { Bound::host_fn(media_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(media_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableString, effects: Effects::THROWS } },
            Operation { name: "toString", length: 0, call: unsafe { Bound::host_fn(media_list_to_string_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(media_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(media_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: false,
        map: None,
    };
}

fn media_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaListClass::<E>::DEF, "MediaList index getter")?;
        impls::media_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn media_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, media_list_index::<E>) } }

fn media_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &MediaListClass::<E>::DEF, impls::media_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn media_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, media_list_count::<E>) } }

fn media_list_get_media_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaListClass::<E>::DEF, "MediaList.mediaText getter")?;
        impls::media_list::media_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_list_get_media_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_list_get_media_text::<E>) } }

fn media_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaListClass::<E>::DEF, "MediaList.length getter")?;
        impls::media_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_list_get_length::<E>) } }

fn media_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaListClass::<E>::DEF, "MediaList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::media_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, media_list_item::<E>) } }

fn media_list_to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaListClass::<E>::DEF, "MediaList.toString")?;
        impls::media_list::to_string(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_list_to_string_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, media_list_to_string::<E>) } }

pub struct CSSRuleListClass<E>(PhantomData<E>);

impl<E: Engine> CSSRuleListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CSSRuleList",
        id: ClassId(7),
        last: ClassId(7),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(css_rule_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(css_rule_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(css_rule_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(css_rule_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: false,
        map: None,
    };
}

fn css_rule_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleListClass::<E>::DEF, "CSSRuleList index getter")?;
        impls::css_rule_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn css_rule_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, css_rule_list_index::<E>) } }

fn css_rule_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &CSSRuleListClass::<E>::DEF, impls::css_rule_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn css_rule_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, css_rule_list_count::<E>) } }

fn css_rule_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleListClass::<E>::DEF, "CSSRuleList.length getter")?;
        impls::css_rule_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_rule_list_get_length::<E>) } }

fn css_rule_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleListClass::<E>::DEF, "CSSRuleList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::css_rule_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, css_rule_list_item::<E>) } }

pub struct CSSRuleClass<E>(PhantomData<E>);

impl<E: Engine> CSSRuleClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CSSRule",
        id: ClassId(8),
        last: ClassId(9),
        parent: None,
        attributes: &[
            Attribute { name: "cssText", get: unsafe { Bound::host_fn(css_rule_get_css_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "type", get: unsafe { Bound::host_fn(css_rule_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentRule", get: unsafe { Bound::host_fn(css_rule_get_parent_rule_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentStyleSheet", get: unsafe { Bound::host_fn(css_rule_get_parent_style_sheet_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[
            Constant { name: "STYLE_RULE", value: 1.0 },
            Constant { name: "CHARSET_RULE", value: 2.0 },
            Constant { name: "IMPORT_RULE", value: 3.0 },
            Constant { name: "MEDIA_RULE", value: 4.0 },
            Constant { name: "FONT_FACE_RULE", value: 5.0 },
            Constant { name: "PAGE_RULE", value: 6.0 },
            Constant { name: "KEYFRAMES_RULE", value: 7.0 },
            Constant { name: "KEYFRAME_RULE", value: 8.0 },
            Constant { name: "MARGIN_RULE", value: 9.0 },
            Constant { name: "NAMESPACE_RULE", value: 10.0 },
            Constant { name: "COUNTER_STYLE_RULE", value: 11.0 },
            Constant { name: "SUPPORTS_RULE", value: 12.0 },
            Constant { name: "FONT_FEATURE_VALUES_RULE", value: 14.0 },
        ],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn css_rule_get_css_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleClass::<E>::DEF, "CSSRule.cssText getter")?;
        impls::css_rule::css_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_get_css_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_rule_get_css_text::<E>) } }

fn css_rule_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleClass::<E>::DEF, "CSSRule.type getter")?;
        impls::css_rule::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_rule_get_type::<E>) } }

fn css_rule_get_parent_rule<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleClass::<E>::DEF, "CSSRule.parentRule getter")?;
        impls::css_rule::parent_rule(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_get_parent_rule_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_rule_get_parent_rule::<E>) } }

fn css_rule_get_parent_style_sheet<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSRuleClass::<E>::DEF, "CSSRule.parentStyleSheet getter")?;
        impls::css_rule::parent_style_sheet(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_rule_get_parent_style_sheet_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_rule_get_parent_style_sheet::<E>) } }

pub struct CSSStyleRuleClass<E>(PhantomData<E>);

impl<E: Engine> CSSStyleRuleClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CSSStyleRule",
        id: ClassId(9),
        last: ClassId(9),
        parent: Some(&CSSRuleClass::<E>::DEF),
        attributes: &[
            Attribute { name: "selectorText", get: unsafe { Bound::host_fn(css_style_rule_get_selector_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn css_style_rule_get_selector_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CSSStyleRuleClass::<E>::DEF, "CSSStyleRule.selectorText getter")?;
        impls::css_style_rule::selector_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn css_style_rule_get_selector_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, css_style_rule_get_selector_text::<E>) } }

pub struct EventTargetClass<E>(PhantomData<E>);

impl<E: Engine> EventTargetClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "EventTarget",
        id: ClassId(10),
        last: ClassId(42),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "addEventListener", length: 2, call: unsafe { Bound::host_fn(event_target_add_event_listener_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Callback, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "removeEventListener", length: 2, call: unsafe { Bound::host_fn(event_target_remove_event_listener_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Callback, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "dispatchEvent", length: 1, call: unsafe { Bound::host_fn(event_target_dispatch_event_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(event_target_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn event_target_add_event_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_target(e, h, this, &EventTargetClass::<E>::DEF, "EventTarget.addEventListener")?;
        cv::need(e, args, 2)?;
        let a0 = cv::atom(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::callback_or_null(e, cv::arg::<E>(args, 1))?;
        let a2 = cv::arg::<E>(args, 2);
        impls::event_target::add_event_listener(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_target_add_event_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_target_add_event_listener::<E>) } }

fn event_target_remove_event_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_target(e, h, this, &EventTargetClass::<E>::DEF, "EventTarget.removeEventListener")?;
        cv::need(e, args, 2)?;
        let a0 = cv::atom(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::callback_or_null(e, cv::arg::<E>(args, 1))?;
        let a2 = cv::arg::<E>(args, 2);
        impls::event_target::remove_event_listener(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_target_remove_event_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_target_remove_event_listener::<E>) } }

fn event_target_dispatch_event<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_target(e, h, this, &EventTargetClass::<E>::DEF, "EventTarget.dispatchEvent")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &EventClass::<E>::DEF)?;
        impls::event_target::dispatch_event(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_target_dispatch_event_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_target_dispatch_event::<E>) } }

fn event_target_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::event_target::constructor(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_target_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_target_constructor::<E>) } }

pub struct MediaQueryListClass<E>(PhantomData<E>);

impl<E: Engine> MediaQueryListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MediaQueryList",
        id: ClassId(11),
        last: ClassId(11),
        parent: Some(&EventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "media", get: unsafe { Bound::host_fn(media_query_list_get_media_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "matches", get: unsafe { Bound::host_fn(media_query_list_get_matches_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "onchange", get: unsafe { Bound::host_fn(media_query_list_get_onchange_abi::<E>) }, set: Some(unsafe { Bound::host_fn(media_query_list_set_onchange_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "addListener", length: 1, call: unsafe { Bound::host_fn(media_query_list_add_listener_abi::<E>) }, sig: Signature { args: &[IdlType::Callback], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "removeListener", length: 1, call: unsafe { Bound::host_fn(media_query_list_remove_listener_abi::<E>) }, sig: Signature { args: &[IdlType::Callback], result: IdlType::Undefined, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn media_query_list_get_media<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.media getter")?;
        impls::media_query_list::media(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_get_media_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_query_list_get_media::<E>) } }

fn media_query_list_get_matches<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.matches getter")?;
        impls::media_query_list::matches(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_get_matches_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_query_list_get_matches::<E>) } }

fn media_query_list_get_onchange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.onchange getter")?;
        impls::media_query_list::onchange(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_get_onchange_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_query_list_get_onchange::<E>) } }

fn media_query_list_set_onchange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.onchange setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::media_query_list::set_onchange(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_set_onchange_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, media_query_list_set_onchange::<E>) } }

fn media_query_list_add_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.addListener")?;
        cv::need(e, args, 1)?;
        let a0 = cv::callback_or_null(e, cv::arg::<E>(args, 0))?;
        impls::media_query_list::add_listener(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_add_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, media_query_list_add_listener::<E>) } }

fn media_query_list_remove_listener<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListClass::<E>::DEF, "MediaQueryList.removeListener")?;
        cv::need(e, args, 1)?;
        let a0 = cv::callback_or_null(e, cv::arg::<E>(args, 0))?;
        impls::media_query_list::remove_listener(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_remove_listener_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, media_query_list_remove_listener::<E>) } }

pub struct AbortSignalClass<E>(PhantomData<E>);

impl<E: Engine> AbortSignalClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "AbortSignal",
        id: ClassId(12),
        last: ClassId(12),
        parent: Some(&EventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "aborted", get: unsafe { Bound::host_fn(abort_signal_get_aborted_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "reason", get: unsafe { Bound::host_fn(abort_signal_get_reason_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "onabort", get: unsafe { Bound::host_fn(abort_signal_get_onabort_abi::<E>) }, set: Some(unsafe { Bound::host_fn(abort_signal_set_onabort_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "throwIfAborted", length: 0, call: unsafe { Bound::host_fn(abort_signal_throw_if_aborted_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::THROWS } },
        ],
        statics: &[
            Operation { name: "abort", length: 0, call: unsafe { Bound::host_fn(abort_signal_abort_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "timeout", length: 1, call: unsafe { Bound::host_fn(abort_signal_timeout_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "any", length: 1, call: unsafe { Bound::host_fn(abort_signal_any_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn abort_signal_get_aborted<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortSignalClass::<E>::DEF, "AbortSignal.aborted getter")?;
        impls::abort_signal::aborted(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_get_aborted_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, abort_signal_get_aborted::<E>) } }

fn abort_signal_get_reason<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortSignalClass::<E>::DEF, "AbortSignal.reason getter")?;
        impls::abort_signal::reason(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_get_reason_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, abort_signal_get_reason::<E>) } }

fn abort_signal_get_onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortSignalClass::<E>::DEF, "AbortSignal.onabort getter")?;
        impls::abort_signal::onabort(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_get_onabort_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, abort_signal_get_onabort::<E>) } }

fn abort_signal_set_onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortSignalClass::<E>::DEF, "AbortSignal.onabort setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::abort_signal::set_onabort(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_set_onabort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, abort_signal_set_onabort::<E>) } }

fn abort_signal_throw_if_aborted<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortSignalClass::<E>::DEF, "AbortSignal.throwIfAborted")?;
        impls::abort_signal::throw_if_aborted(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_throw_if_aborted_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_signal_throw_if_aborted::<E>) } }

fn abort_signal_abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        impls::abort_signal::abort(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_abort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_signal_abort::<E>) } }

fn abort_signal_timeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::enforce_u64(e, h, cv::arg::<E>(args, 0))?;
        impls::abort_signal::timeout(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_timeout_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_signal_timeout::<E>) } }

fn abort_signal_any<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::abort_signal::any(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_signal_any_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_signal_any::<E>) } }

pub struct NodeClass<E>(PhantomData<E>);

impl<E: Engine> NodeClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Node",
        id: ClassId(13),
        last: ClassId(39),
        parent: Some(&EventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "nodeType", get: unsafe { Bound::host_fn(node_get_node_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nodeName", get: unsafe { Bound::host_fn(node_get_node_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "baseURI", get: unsafe { Bound::host_fn(node_get_base_uri_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "isConnected", get: unsafe { Bound::host_fn(node_get_is_connected_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ownerDocument", get: unsafe { Bound::host_fn(node_get_owner_document_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentNode", get: unsafe { Bound::host_fn(node_get_parent_node_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentElement", get: unsafe { Bound::host_fn(node_get_parent_element_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "childNodes", get: unsafe { Bound::host_fn(node_get_child_nodes_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "firstChild", get: unsafe { Bound::host_fn(node_get_first_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastChild", get: unsafe { Bound::host_fn(node_get_last_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "previousSibling", get: unsafe { Bound::host_fn(node_get_previous_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nextSibling", get: unsafe { Bound::host_fn(node_get_next_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nodeValue", get: unsafe { Bound::host_fn(node_get_node_value_abi::<E>) }, set: Some(unsafe { Bound::host_fn(node_set_node_value_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "textContent", get: unsafe { Bound::host_fn(node_get_text_content_abi::<E>) }, set: Some(unsafe { Bound::host_fn(node_set_text_content_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "hasChildNodes", length: 0, call: unsafe { Bound::host_fn(node_has_child_nodes_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
            Operation { name: "cloneNode", length: 0, call: unsafe { Bound::host_fn(node_clone_node_abi::<E>) }, sig: Signature { args: &[IdlType::Boolean], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "isEqualNode", length: 1, call: unsafe { Bound::host_fn(node_is_equal_node_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Boolean, effects: Effects::THROWS } },
            Operation { name: "isSameNode", length: 1, call: unsafe { Bound::host_fn(node_is_same_node_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Boolean, effects: Effects::THROWS } },
            Operation { name: "compareDocumentPosition", length: 1, call: unsafe { Bound::host_fn(node_compare_document_position_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Number, effects: Effects::THROWS } },
            Operation { name: "contains", length: 1, call: unsafe { Bound::host_fn(node_contains_abi::<E>) }, sig: Signature { args: &[IdlType::NullableObject], result: IdlType::Boolean, effects: Effects::THROWS } },
            Operation { name: "insertBefore", length: 2, call: unsafe { Bound::host_fn(node_insert_before_abi::<E>) }, sig: Signature { args: &[IdlType::Object, IdlType::NullableObject], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "appendChild", length: 1, call: unsafe { Bound::host_fn(node_append_child_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeChild", length: 1, call: unsafe { Bound::host_fn(node_remove_child_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "getRootNode", length: 0, call: unsafe { Bound::host_fn(node_get_root_node_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Object, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[
            Constant { name: "ELEMENT_NODE", value: 1.0 },
            Constant { name: "ATTRIBUTE_NODE", value: 2.0 },
            Constant { name: "TEXT_NODE", value: 3.0 },
            Constant { name: "PROCESSING_INSTRUCTION_NODE", value: 7.0 },
            Constant { name: "COMMENT_NODE", value: 8.0 },
            Constant { name: "DOCUMENT_NODE", value: 9.0 },
            Constant { name: "DOCUMENT_TYPE_NODE", value: 10.0 },
            Constant { name: "DOCUMENT_FRAGMENT_NODE", value: 11.0 },
            Constant { name: "DOCUMENT_POSITION_DISCONNECTED", value: 1.0 },
            Constant { name: "DOCUMENT_POSITION_PRECEDING", value: 2.0 },
            Constant { name: "DOCUMENT_POSITION_FOLLOWING", value: 4.0 },
            Constant { name: "DOCUMENT_POSITION_CONTAINS", value: 8.0 },
            Constant { name: "DOCUMENT_POSITION_CONTAINED_BY", value: 16.0 },
            Constant { name: "DOCUMENT_POSITION_IMPLEMENTATION_SPECIFIC", value: 32.0 },
        ],
        interceptors: None,
        ops: Some(&NodeOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn node_get_node_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.nodeType getter")?;
        impls::node::node_type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_node_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_node_type::<E>) } }

fn node_get_node_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.nodeName getter")?;
        impls::node::node_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_node_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_node_name::<E>) } }

fn node_get_base_uri<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.baseURI getter")?;
        impls::node::base_uri(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_base_uri_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_base_uri::<E>) } }

fn node_get_is_connected<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.isConnected getter")?;
        impls::node::is_connected(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_is_connected_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_is_connected::<E>) } }

fn node_get_owner_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.ownerDocument getter")?;
        impls::node::owner_document(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_owner_document_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_owner_document::<E>) } }

fn node_get_parent_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.parentNode getter")?;
        impls::node::parent_node(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_parent_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_parent_node::<E>) } }

fn node_get_parent_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.parentElement getter")?;
        impls::node::parent_element(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_parent_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_parent_element::<E>) } }

fn node_get_child_nodes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.childNodes getter")?;
        impls::node::child_nodes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_child_nodes_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_child_nodes::<E>) } }

fn node_get_first_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.firstChild getter")?;
        impls::node::first_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_first_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_first_child::<E>) } }

fn node_get_last_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.lastChild getter")?;
        impls::node::last_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_last_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_last_child::<E>) } }

fn node_get_previous_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.previousSibling getter")?;
        impls::node::previous_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_previous_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_previous_sibling::<E>) } }

fn node_get_next_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.nextSibling getter")?;
        impls::node::next_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_next_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_next_sibling::<E>) } }

fn node_get_node_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.nodeValue getter")?;
        impls::node::node_value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_node_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_node_value::<E>) } }

fn node_set_node_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.nodeValue setter")?;
        let value = cv::dom_string_or_null(e, h, value)?;
        impls::node::set_node_value(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_set_node_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, node_set_node_value::<E>) } }

fn node_get_text_content<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.textContent getter")?;
        impls::node::text_content(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_text_content_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_get_text_content::<E>) } }

fn node_set_text_content<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.textContent setter")?;
        let value = cv::dom_string_or_null(e, h, value)?;
        impls::node::set_text_content(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_set_text_content_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, node_set_text_content::<E>) } }

fn node_has_child_nodes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.hasChildNodes")?;
        impls::node::has_child_nodes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_has_child_nodes_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_has_child_nodes::<E>) } }

fn node_clone_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.cloneNode")?;
        let a0 = cv::boolean_or(e, cv::arg::<E>(args, 0), false);
        impls::node::clone_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_clone_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_clone_node::<E>) } }

fn node_is_equal_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.isEqualNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::node::is_equal_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_is_equal_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_is_equal_node::<E>) } }

fn node_is_same_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_target(e, h, this, &NodeClass::<E>::DEF, "Node.isSameNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::node::is_same_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_is_same_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_is_same_node::<E>) } }

fn node_compare_document_position<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.compareDocumentPosition")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::node::compare_document_position(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_compare_document_position_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_compare_document_position::<E>) } }

fn node_contains<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.contains")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node_or_null(e, h, cv::arg::<E>(args, 0), &NodeClass::<E>::DEF)?;
        impls::node::contains(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_contains_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_contains::<E>) } }

fn node_insert_before<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.insertBefore")?;
        cv::need(e, args, 2)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &NodeClass::<E>::DEF)?;
        let a1 = cv::node_or_null(e, h, cv::arg::<E>(args, 1), &NodeClass::<E>::DEF)?;
        impls::node::insert_before(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_insert_before_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_insert_before::<E>) } }

fn node_append_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.appendChild")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &NodeClass::<E>::DEF)?;
        impls::node::append_child(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_append_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_append_child::<E>) } }

fn node_remove_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.removeChild")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &NodeClass::<E>::DEF)?;
        impls::node::remove_child(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_remove_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_remove_child::<E>) } }

fn node_get_root_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &NodeClass::<E>::DEF, "Node.getRootNode")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::node::get_root_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_get_root_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_get_root_node::<E>) } }

pub struct AttrClass<E>(PhantomData<E>);

impl<E: Engine> AttrClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Attr",
        id: ClassId(14),
        last: ClassId(14),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "namespaceURI", get: unsafe { Bound::host_fn(attr_get_namespace_uri_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "prefix", get: unsafe { Bound::host_fn(attr_get_prefix_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "localName", get: unsafe { Bound::host_fn(attr_get_local_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "name", get: unsafe { Bound::host_fn(attr_get_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "value", get: unsafe { Bound::host_fn(attr_get_value_abi::<E>) }, set: Some(unsafe { Bound::host_fn(attr_set_value_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "ownerElement", get: unsafe { Bound::host_fn(attr_get_owner_element_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "specified", get: unsafe { Bound::host_fn(attr_get_specified_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nodeType", get: unsafe { Bound::host_fn(attr_get_node_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nodeName", get: unsafe { Bound::host_fn(attr_get_node_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "baseURI", get: unsafe { Bound::host_fn(attr_get_base_uri_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "isConnected", get: unsafe { Bound::host_fn(attr_get_is_connected_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ownerDocument", get: unsafe { Bound::host_fn(attr_get_owner_document_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentNode", get: unsafe { Bound::host_fn(attr_get_parent_node_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "parentElement", get: unsafe { Bound::host_fn(attr_get_parent_element_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "firstChild", get: unsafe { Bound::host_fn(attr_get_first_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastChild", get: unsafe { Bound::host_fn(attr_get_last_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "previousSibling", get: unsafe { Bound::host_fn(attr_get_previous_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nextSibling", get: unsafe { Bound::host_fn(attr_get_next_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nodeValue", get: unsafe { Bound::host_fn(attr_get_node_value_abi::<E>) }, set: Some(unsafe { Bound::host_fn(attr_set_node_value_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "textContent", get: unsafe { Bound::host_fn(attr_get_text_content_abi::<E>) }, set: Some(unsafe { Bound::host_fn(attr_set_text_content_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "hasChildNodes", length: 0, call: unsafe { Bound::host_fn(attr_has_child_nodes_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
            Operation { name: "compareDocumentPosition", length: 1, call: unsafe { Bound::host_fn(attr_compare_document_position_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Number, effects: Effects::THROWS } },
            Operation { name: "cloneNode", length: 0, call: unsafe { Bound::host_fn(attr_clone_node_abi::<E>) }, sig: Signature { args: &[IdlType::Boolean], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "isEqualNode", length: 1, call: unsafe { Bound::host_fn(attr_is_equal_node_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Boolean, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn attr_get_namespace_uri<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.namespaceURI getter")?;
        impls::attr::namespace_uri(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_namespace_uri_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_namespace_uri::<E>) } }

fn attr_get_prefix<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.prefix getter")?;
        impls::attr::prefix(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_prefix_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_prefix::<E>) } }

fn attr_get_local_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.localName getter")?;
        impls::attr::local_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_local_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_local_name::<E>) } }

fn attr_get_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.name getter")?;
        impls::attr::name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_name::<E>) } }

fn attr_get_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.value getter")?;
        impls::attr::value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_value::<E>) } }

fn attr_set_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.value setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::attr::set_value(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_set_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, attr_set_value::<E>) } }

fn attr_get_owner_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.ownerElement getter")?;
        impls::attr::owner_element(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_owner_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_owner_element::<E>) } }

fn attr_get_specified<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.specified getter")?;
        impls::attr::specified(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_specified_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_specified::<E>) } }

fn attr_get_node_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.nodeType getter")?;
        impls::attr::node_type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_node_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_node_type::<E>) } }

fn attr_get_node_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.nodeName getter")?;
        impls::attr::node_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_node_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_node_name::<E>) } }

fn attr_get_base_uri<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.baseURI getter")?;
        impls::attr::base_uri(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_base_uri_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_base_uri::<E>) } }

fn attr_get_is_connected<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.isConnected getter")?;
        impls::attr::is_connected(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_is_connected_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_is_connected::<E>) } }

fn attr_get_owner_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.ownerDocument getter")?;
        impls::attr::owner_document(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_owner_document_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_owner_document::<E>) } }

fn attr_get_parent_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.parentNode getter")?;
        impls::attr::parent_node(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_parent_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_parent_node::<E>) } }

fn attr_get_parent_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.parentElement getter")?;
        impls::attr::parent_element(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_parent_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_parent_element::<E>) } }

fn attr_get_first_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.firstChild getter")?;
        impls::attr::first_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_first_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_first_child::<E>) } }

fn attr_get_last_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.lastChild getter")?;
        impls::attr::last_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_last_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_last_child::<E>) } }

fn attr_get_previous_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.previousSibling getter")?;
        impls::attr::previous_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_previous_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_previous_sibling::<E>) } }

fn attr_get_next_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.nextSibling getter")?;
        impls::attr::next_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_next_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_next_sibling::<E>) } }

fn attr_get_node_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.nodeValue getter")?;
        impls::attr::node_value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_node_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_node_value::<E>) } }

fn attr_set_node_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.nodeValue setter")?;
        let value = cv::dom_string_or_null(e, h, value)?;
        impls::attr::set_node_value(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_set_node_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, attr_set_node_value::<E>) } }

fn attr_get_text_content<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.textContent getter")?;
        impls::attr::text_content(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_get_text_content_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, attr_get_text_content::<E>) } }

fn attr_set_text_content<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.textContent setter")?;
        let value = cv::dom_string_or_null(e, h, value)?;
        impls::attr::set_text_content(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_set_text_content_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, attr_set_text_content::<E>) } }

fn attr_has_child_nodes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.hasChildNodes")?;
        impls::attr::has_child_nodes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_has_child_nodes_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, attr_has_child_nodes::<E>) } }

fn attr_compare_document_position<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.compareDocumentPosition")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::attr::compare_document_position(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_compare_document_position_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, attr_compare_document_position::<E>) } }

fn attr_clone_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.cloneNode")?;
        let a0 = cv::boolean_or(e, cv::arg::<E>(args, 0), false);
        impls::attr::clone_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_clone_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, attr_clone_node::<E>) } }

fn attr_is_equal_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AttrClass::<E>::DEF, "Attr.isEqualNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::attr::is_equal_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn attr_is_equal_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, attr_is_equal_node::<E>) } }

pub struct ElementClass<E>(PhantomData<E>);

impl<E: Engine> ElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Element",
        id: ClassId(15),
        last: ClassId(31),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "namespaceURI", get: unsafe { Bound::host_fn(element_get_namespace_uri_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "prefix", get: unsafe { Bound::host_fn(element_get_prefix_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "localName", get: unsafe { Bound::host_fn(element_get_local_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "tagName", get: unsafe { Bound::host_fn(element_get_tag_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "id", get: unsafe { Bound::host_fn(element_get_id_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_id_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "className", get: unsafe { Bound::host_fn(element_get_class_name_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_class_name_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "classList", get: unsafe { Bound::host_fn(element_get_class_list_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_class_list_abi::<E>) }), sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "style", get: unsafe { Bound::host_fn(element_get_style_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_style_abi::<E>) }), sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "dataset", get: unsafe { Bound::host_fn(element_get_dataset_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "innerHTML", get: unsafe { Bound::host_fn(element_get_inner_html_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_inner_html_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "outerHTML", get: unsafe { Bound::host_fn(element_get_outer_html_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_outer_html_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "attributes", get: unsafe { Bound::host_fn(element_get_attributes_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "previousElementSibling", get: unsafe { Bound::host_fn(element_get_previous_element_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nextElementSibling", get: unsafe { Bound::host_fn(element_get_next_element_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "children", get: unsafe { Bound::host_fn(element_get_children_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "firstElementChild", get: unsafe { Bound::host_fn(element_get_first_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastElementChild", get: unsafe { Bound::host_fn(element_get_last_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "childElementCount", get: unsafe { Bound::host_fn(element_get_child_element_count_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "scrollTop", get: unsafe { Bound::host_fn(element_get_scroll_top_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_scroll_top_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "scrollLeft", get: unsafe { Bound::host_fn(element_get_scroll_left_abi::<E>) }, set: Some(unsafe { Bound::host_fn(element_set_scroll_left_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "scrollWidth", get: unsafe { Bound::host_fn(element_get_scroll_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "scrollHeight", get: unsafe { Bound::host_fn(element_get_scroll_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "clientTop", get: unsafe { Bound::host_fn(element_get_client_top_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "clientLeft", get: unsafe { Bound::host_fn(element_get_client_left_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "clientWidth", get: unsafe { Bound::host_fn(element_get_client_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "clientHeight", get: unsafe { Bound::host_fn(element_get_client_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "hasAttributes", length: 0, call: unsafe { Bound::host_fn(element_has_attributes_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
            Operation { name: "getAttributeNames", length: 0, call: unsafe { Bound::host_fn(element_get_attribute_names_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::NONE } },
            Operation { name: "getAttribute", length: 1, call: unsafe { Bound::host_fn(element_get_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getAttributeNS", length: 2, call: unsafe { Bound::host_fn(element_get_attribute_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setAttribute", length: 2, call: unsafe { Bound::host_fn(element_set_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "setAttributeNS", length: 3, call: unsafe { Bound::host_fn(element_set_attribute_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeAttribute", length: 1, call: unsafe { Bound::host_fn(element_remove_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeAttributeNS", length: 2, call: unsafe { Bound::host_fn(element_remove_attribute_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "toggleAttribute", length: 1, call: unsafe { Bound::host_fn(element_toggle_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "hasAttribute", length: 1, call: unsafe { Bound::host_fn(element_has_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "hasAttributeNS", length: 2, call: unsafe { Bound::host_fn(element_has_attribute_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getAttributeNode", length: 1, call: unsafe { Bound::host_fn(element_get_attribute_node_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getAttributeNodeNS", length: 2, call: unsafe { Bound::host_fn(element_get_attribute_node_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setAttributeNode", length: 1, call: unsafe { Bound::host_fn(element_set_attribute_node_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "setAttributeNodeNS", length: 1, call: unsafe { Bound::host_fn(element_set_attribute_node_ns_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "removeAttributeNode", length: 1, call: unsafe { Bound::host_fn(element_remove_attribute_node_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "closest", length: 1, call: unsafe { Bound::host_fn(element_closest_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "matches", length: 1, call: unsafe { Bound::host_fn(element_matches_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "webkitMatchesSelector", length: 1, call: unsafe { Bound::host_fn(element_webkit_matches_selector_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getElementsByTagName", length: 1, call: unsafe { Bound::host_fn(element_get_elements_by_tag_name_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getElementsByClassName", length: 1, call: unsafe { Bound::host_fn(element_get_elements_by_class_name_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "remove", length: 0, call: unsafe { Bound::host_fn(element_remove_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
            Operation { name: "prepend", length: 0, call: unsafe { Bound::host_fn(element_prepend_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "append", length: 0, call: unsafe { Bound::host_fn(element_append_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "querySelector", length: 1, call: unsafe { Bound::host_fn(element_query_selector_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "querySelectorAll", length: 1, call: unsafe { Bound::host_fn(element_query_selector_all_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "getClientRects", length: 0, call: unsafe { Bound::host_fn(element_get_client_rects_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::NONE } },
            Operation { name: "getBoundingClientRect", length: 0, call: unsafe { Bound::host_fn(element_get_bounding_client_rect_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn element_get_namespace_uri<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.namespaceURI getter")?;
        impls::element::namespace_uri(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_namespace_uri_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_namespace_uri::<E>) } }

fn element_get_prefix<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.prefix getter")?;
        impls::element::prefix(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_prefix_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_prefix::<E>) } }

fn element_get_local_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.localName getter")?;
        impls::element::local_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_local_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_local_name::<E>) } }

fn element_get_tag_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.tagName getter")?;
        impls::element::tag_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_tag_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_tag_name::<E>) } }

fn element_get_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.id getter")?;
        impls::element::id(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_id::<E>) } }

fn element_set_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.id setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::element::set_id(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_id::<E>) } }

fn element_get_class_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.className getter")?;
        impls::element::class_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_class_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_class_name::<E>) } }

fn element_set_class_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.className setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::element::set_class_name(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_class_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_class_name::<E>) } }

fn element_get_class_list<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.classList getter")?;
        impls::element::class_list(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_class_list_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_class_list::<E>) } }

fn element_set_class_list<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.classList setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::element::set_class_list(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_class_list_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_class_list::<E>) } }

fn element_get_style<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.style getter")?;
        impls::element::style(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_style_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_style::<E>) } }

fn element_set_style<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.style setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::element::set_style(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_style_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_style::<E>) } }

fn element_get_dataset<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.dataset getter")?;
        impls::element::dataset(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_dataset_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_dataset::<E>) } }

fn element_get_inner_html<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.innerHTML getter")?;
        impls::element::inner_html(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_inner_html_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_inner_html::<E>) } }

fn element_set_inner_html<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.innerHTML setter")?;
        let value = cv::dom_string_null_empty(e, h, value)?;
        impls::element::set_inner_html(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_inner_html_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_inner_html::<E>) } }

fn element_get_outer_html<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.outerHTML getter")?;
        impls::element::outer_html(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_outer_html_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_outer_html::<E>) } }

fn element_set_outer_html<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.outerHTML setter")?;
        let value = cv::dom_string_null_empty(e, h, value)?;
        impls::element::set_outer_html(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_outer_html_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_outer_html::<E>) } }

fn element_get_attributes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.attributes getter")?;
        impls::element::attributes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attributes_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_attributes::<E>) } }

fn element_get_previous_element_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.previousElementSibling getter")?;
        impls::element::previous_element_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_previous_element_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_previous_element_sibling::<E>) } }

fn element_get_next_element_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.nextElementSibling getter")?;
        impls::element::next_element_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_next_element_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_next_element_sibling::<E>) } }

fn element_get_children<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.children getter")?;
        impls::element::children(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_children_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_children::<E>) } }

fn element_get_first_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.firstElementChild getter")?;
        impls::element::first_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_first_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_first_element_child::<E>) } }

fn element_get_last_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.lastElementChild getter")?;
        impls::element::last_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_last_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_last_element_child::<E>) } }

fn element_get_child_element_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.childElementCount getter")?;
        impls::element::child_element_count(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_child_element_count_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_child_element_count::<E>) } }

fn element_get_scroll_top<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollTop getter")?;
        impls::element::scroll_top(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_scroll_top_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_scroll_top::<E>) } }

fn element_set_scroll_top<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollTop setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::element::set_scroll_top(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_scroll_top_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_scroll_top::<E>) } }

fn element_get_scroll_left<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollLeft getter")?;
        impls::element::scroll_left(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_scroll_left_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_scroll_left::<E>) } }

fn element_set_scroll_left<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollLeft setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::element::set_scroll_left(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_scroll_left_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, element_set_scroll_left::<E>) } }

fn element_get_scroll_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollWidth getter")?;
        impls::element::scroll_width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_scroll_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_scroll_width::<E>) } }

fn element_get_scroll_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.scrollHeight getter")?;
        impls::element::scroll_height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_scroll_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_scroll_height::<E>) } }

fn element_get_client_top<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.clientTop getter")?;
        impls::element::client_top(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_client_top_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_client_top::<E>) } }

fn element_get_client_left<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.clientLeft getter")?;
        impls::element::client_left(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_client_left_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_client_left::<E>) } }

fn element_get_client_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.clientWidth getter")?;
        impls::element::client_width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_client_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_client_width::<E>) } }

fn element_get_client_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.clientHeight getter")?;
        impls::element::client_height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_client_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, element_get_client_height::<E>) } }

fn element_has_attributes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.hasAttributes")?;
        impls::element::has_attributes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_has_attributes_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_has_attributes::<E>) } }

fn element_get_attribute_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getAttributeNames")?;
        impls::element::get_attribute_names(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attribute_names_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_attribute_names::<E>) } }

fn element_get_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getAttribute")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::get_attribute(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_attribute::<E>) } }

fn element_get_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getAttributeNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::element::get_attribute_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attribute_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_attribute_ns::<E>) } }

fn element_set_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.setAttribute")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::element::set_attribute(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_set_attribute::<E>) } }

fn element_set_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.setAttributeNS")?;
        cv::need(e, args, 3)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string(e, h, cv::arg::<E>(args, 2))?;
        impls::element::set_attribute_ns(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_attribute_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_set_attribute_ns::<E>) } }

fn element_remove_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.removeAttribute")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::remove_attribute(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_remove_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_remove_attribute::<E>) } }

fn element_remove_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.removeAttributeNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::element::remove_attribute_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_remove_attribute_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_remove_attribute_ns::<E>) } }

fn element_toggle_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.toggleAttribute")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::element::toggle_attribute(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_toggle_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_toggle_attribute::<E>) } }

fn element_has_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.hasAttribute")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::has_attribute(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_has_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_has_attribute::<E>) } }

fn element_has_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.hasAttributeNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::element::has_attribute_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_has_attribute_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_has_attribute_ns::<E>) } }

fn element_get_attribute_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getAttributeNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::get_attribute_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attribute_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_attribute_node::<E>) } }

fn element_get_attribute_node_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getAttributeNodeNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::element::get_attribute_node_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_attribute_node_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_attribute_node_ns::<E>) } }

fn element_set_attribute_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.setAttributeNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &AttrClass::<E>::DEF)?;
        impls::element::set_attribute_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_attribute_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_set_attribute_node::<E>) } }

fn element_set_attribute_node_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.setAttributeNodeNS")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &AttrClass::<E>::DEF)?;
        impls::element::set_attribute_node_ns(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_set_attribute_node_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_set_attribute_node_ns::<E>) } }

fn element_remove_attribute_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.removeAttributeNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::side(e, h, cv::arg::<E>(args, 0), &AttrClass::<E>::DEF)?;
        impls::element::remove_attribute_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_remove_attribute_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_remove_attribute_node::<E>) } }

fn element_closest<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.closest")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::closest(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_closest_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_closest::<E>) } }

fn element_matches<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.matches")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::matches(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_matches_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_matches::<E>) } }

fn element_webkit_matches_selector<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.webkitMatchesSelector")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::webkit_matches_selector(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_webkit_matches_selector_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_webkit_matches_selector::<E>) } }

fn element_get_elements_by_tag_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getElementsByTagName")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::get_elements_by_tag_name(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_elements_by_tag_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_elements_by_tag_name::<E>) } }

fn element_get_elements_by_class_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getElementsByClassName")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::get_elements_by_class_name(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_elements_by_class_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_elements_by_class_name::<E>) } }

fn element_remove<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.remove")?;
        impls::element::remove(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_remove_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_remove::<E>) } }

fn element_prepend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.prepend")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::element::prepend(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_prepend_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_prepend::<E>) } }

fn element_append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.append")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::element::append(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_append_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_append::<E>) } }

fn element_query_selector<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.querySelector")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::query_selector(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_query_selector_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_query_selector::<E>) } }

fn element_query_selector_all<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.querySelectorAll")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::element::query_selector_all(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_query_selector_all_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_query_selector_all::<E>) } }

fn element_get_client_rects<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getClientRects")?;
        impls::element::get_client_rects(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_client_rects_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_client_rects::<E>) } }

fn element_get_bounding_client_rect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ElementClass::<E>::DEF, "Element.getBoundingClientRect")?;
        impls::element::get_bounding_client_rect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn element_get_bounding_client_rect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, element_get_bounding_client_rect::<E>) } }

pub struct HTMLElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLElement",
        id: ClassId(16),
        last: ClassId(31),
        parent: Some(&ElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "title", get: unsafe { Bound::host_fn(html_element_get_title_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_title_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "lang", get: unsafe { Bound::host_fn(html_element_get_lang_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_lang_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "dir", get: unsafe { Bound::host_fn(html_element_get_dir_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_dir_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "hidden", get: unsafe { Bound::host_fn(html_element_get_hidden_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_hidden_abi::<E>) }), sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "nonce", get: unsafe { Bound::host_fn(html_element_get_nonce_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_nonce_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "onclick", get: unsafe { Bound::host_fn(html_element_get_onclick_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_onclick_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onerror", get: unsafe { Bound::host_fn(html_element_get_onerror_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_onerror_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onload", get: unsafe { Bound::host_fn(html_element_get_onload_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_element_set_onload_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "offsetParent", get: unsafe { Bound::host_fn(html_element_get_offset_parent_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "offsetTop", get: unsafe { Bound::host_fn(html_element_get_offset_top_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "offsetLeft", get: unsafe { Bound::host_fn(html_element_get_offset_left_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "offsetWidth", get: unsafe { Bound::host_fn(html_element_get_offset_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "offsetHeight", get: unsafe { Bound::host_fn(html_element_get_offset_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_element_get_title<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.title getter")?;
        impls::html_element::title(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_title_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_title::<E>) } }

fn html_element_set_title<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.title setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_element::set_title(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_title_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_title::<E>) } }

fn html_element_get_lang<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.lang getter")?;
        impls::html_element::lang(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_lang_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_lang::<E>) } }

fn html_element_set_lang<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.lang setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_element::set_lang(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_lang_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_lang::<E>) } }

fn html_element_get_dir<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.dir getter")?;
        impls::html_element::dir(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_dir_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_dir::<E>) } }

fn html_element_set_dir<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.dir setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_element::set_dir(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_dir_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_dir::<E>) } }

fn html_element_get_hidden<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.hidden getter")?;
        impls::html_element::hidden(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_hidden_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_hidden::<E>) } }

fn html_element_set_hidden<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.hidden setter")?;
        impls::html_element::set_hidden(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_hidden_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_hidden::<E>) } }

fn html_element_get_nonce<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.nonce getter")?;
        impls::html_element::nonce(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_nonce_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_nonce::<E>) } }

fn html_element_set_nonce<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.nonce setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_element::set_nonce(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_nonce_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_nonce::<E>) } }

fn html_element_get_onclick<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onclick getter")?;
        impls::html_element::onclick(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_onclick_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_onclick::<E>) } }

fn html_element_set_onclick<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onclick setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::html_element::set_onclick(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_onclick_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_onclick::<E>) } }

fn html_element_get_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onerror getter")?;
        impls::html_element::onerror(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_onerror::<E>) } }

fn html_element_set_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onerror setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::html_element::set_onerror(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_onerror::<E>) } }

fn html_element_get_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onload getter")?;
        impls::html_element::onload(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_onload::<E>) } }

fn html_element_set_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.onload setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::html_element::set_onload(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_set_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_element_set_onload::<E>) } }

fn html_element_get_offset_parent<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.offsetParent getter")?;
        impls::html_element::offset_parent(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_offset_parent_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_offset_parent::<E>) } }

fn html_element_get_offset_top<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.offsetTop getter")?;
        impls::html_element::offset_top(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_offset_top_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_offset_top::<E>) } }

fn html_element_get_offset_left<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.offsetLeft getter")?;
        impls::html_element::offset_left(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_offset_left_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_offset_left::<E>) } }

fn html_element_get_offset_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.offsetWidth getter")?;
        impls::html_element::offset_width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_offset_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_offset_width::<E>) } }

fn html_element_get_offset_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLElementClass::<E>::DEF, "HTMLElement.offsetHeight getter")?;
        impls::html_element::offset_height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_element_get_offset_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_element_get_offset_height::<E>) } }

pub struct HTMLUnknownElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLUnknownElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLUnknownElement",
        id: ClassId(17),
        last: ClassId(17),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLHtmlElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLHtmlElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLHtmlElement",
        id: ClassId(18),
        last: ClassId(18),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLHeadElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLHeadElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLHeadElement",
        id: ClassId(19),
        last: ClassId(19),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLBodyElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLBodyElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLBodyElement",
        id: ClassId(20),
        last: ClassId(20),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "onerror", get: unsafe { Bound::host_fn(html_body_element_get_onerror_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_body_element_set_onerror_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onload", get: unsafe { Bound::host_fn(html_body_element_get_onload_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_body_element_set_onload_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_body_element_get_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLBodyElementClass::<E>::DEF, "HTMLBodyElement.onerror getter")?;
        impls::html_body_element::onerror(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_body_element_get_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_body_element_get_onerror::<E>) } }

fn html_body_element_set_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLBodyElementClass::<E>::DEF, "HTMLBodyElement.onerror setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::html_body_element::set_onerror(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_body_element_set_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_body_element_set_onerror::<E>) } }

fn html_body_element_get_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLBodyElementClass::<E>::DEF, "HTMLBodyElement.onload getter")?;
        impls::html_body_element::onload(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_body_element_get_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_body_element_get_onload::<E>) } }

fn html_body_element_set_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLBodyElementClass::<E>::DEF, "HTMLBodyElement.onload setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::html_body_element::set_onload(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_body_element_set_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_body_element_set_onload::<E>) } }

pub struct HTMLDivElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLDivElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLDivElement",
        id: ClassId(21),
        last: ClassId(21),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLSpanElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLSpanElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLSpanElement",
        id: ClassId(22),
        last: ClassId(22),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLAnchorElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLAnchorElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLAnchorElement",
        id: ClassId(23),
        last: ClassId(23),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "target", get: unsafe { Bound::host_fn(html_anchor_element_get_target_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_anchor_element_set_target_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "rel", get: unsafe { Bound::host_fn(html_anchor_element_get_rel_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_anchor_element_set_rel_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "href", get: unsafe { Bound::host_fn(html_anchor_element_get_href_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_anchor_element_set_href_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_anchor_element_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.target getter")?;
        impls::html_anchor_element::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_anchor_element_get_target::<E>) } }

fn html_anchor_element_set_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.target setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_anchor_element::set_target(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_set_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_anchor_element_set_target::<E>) } }

fn html_anchor_element_get_rel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.rel getter")?;
        impls::html_anchor_element::rel(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_get_rel_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_anchor_element_get_rel::<E>) } }

fn html_anchor_element_set_rel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.rel setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_anchor_element::set_rel(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_set_rel_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_anchor_element_set_rel::<E>) } }

fn html_anchor_element_get_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.href getter")?;
        impls::html_anchor_element::href(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_get_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_anchor_element_get_href::<E>) } }

fn html_anchor_element_set_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLAnchorElementClass::<E>::DEF, "HTMLAnchorElement.href setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_anchor_element::set_href(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_anchor_element_set_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_anchor_element_set_href::<E>) } }

pub struct HTMLLinkElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLLinkElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLLinkElement",
        id: ClassId(24),
        last: ClassId(24),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "href", get: unsafe { Bound::host_fn(html_link_element_get_href_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_link_element_set_href_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "rel", get: unsafe { Bound::host_fn(html_link_element_get_rel_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_link_element_set_rel_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "sheet", get: unsafe { Bound::host_fn(html_link_element_get_sheet_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_link_element_get_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLLinkElementClass::<E>::DEF, "HTMLLinkElement.href getter")?;
        impls::html_link_element::href(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_link_element_get_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_link_element_get_href::<E>) } }

fn html_link_element_set_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLLinkElementClass::<E>::DEF, "HTMLLinkElement.href setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_link_element::set_href(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_link_element_set_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_link_element_set_href::<E>) } }

fn html_link_element_get_rel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLLinkElementClass::<E>::DEF, "HTMLLinkElement.rel getter")?;
        impls::html_link_element::rel(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_link_element_get_rel_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_link_element_get_rel::<E>) } }

fn html_link_element_set_rel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLLinkElementClass::<E>::DEF, "HTMLLinkElement.rel setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_link_element::set_rel(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_link_element_set_rel_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_link_element_set_rel::<E>) } }

fn html_link_element_get_sheet<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLLinkElementClass::<E>::DEF, "HTMLLinkElement.sheet getter")?;
        impls::html_link_element::sheet(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_link_element_get_sheet_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_link_element_get_sheet::<E>) } }

pub struct HTMLStyleElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLStyleElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLStyleElement",
        id: ClassId(25),
        last: ClassId(25),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "sheet", get: unsafe { Bound::host_fn(html_style_element_get_sheet_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_style_element_get_sheet<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLStyleElementClass::<E>::DEF, "HTMLStyleElement.sheet getter")?;
        impls::html_style_element::sheet(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_style_element_get_sheet_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_style_element_get_sheet::<E>) } }

pub struct HTMLImageElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLImageElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLImageElement",
        id: ClassId(26),
        last: ClassId(26),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "alt", get: unsafe { Bound::host_fn(html_image_element_get_alt_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_image_element_set_alt_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "src", get: unsafe { Bound::host_fn(html_image_element_get_src_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_image_element_set_src_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_image_element_get_alt<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLImageElementClass::<E>::DEF, "HTMLImageElement.alt getter")?;
        impls::html_image_element::alt(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_image_element_get_alt_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_image_element_get_alt::<E>) } }

fn html_image_element_set_alt<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLImageElementClass::<E>::DEF, "HTMLImageElement.alt setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_image_element::set_alt(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_image_element_set_alt_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_image_element_set_alt::<E>) } }

fn html_image_element_get_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLImageElementClass::<E>::DEF, "HTMLImageElement.src getter")?;
        impls::html_image_element::src(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_image_element_get_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_image_element_get_src::<E>) } }

fn html_image_element_set_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLImageElementClass::<E>::DEF, "HTMLImageElement.src setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_image_element::set_src(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_image_element_set_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_image_element_set_src::<E>) } }

pub struct HTMLIFrameElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLIFrameElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLIFrameElement",
        id: ClassId(27),
        last: ClassId(27),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "src", get: unsafe { Bound::host_fn(html_iframe_element_get_src_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_iframe_element_set_src_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "srcdoc", get: unsafe { Bound::host_fn(html_iframe_element_get_srcdoc_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_iframe_element_set_srcdoc_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "name", get: unsafe { Bound::host_fn(html_iframe_element_get_name_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_iframe_element_set_name_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "width", get: unsafe { Bound::host_fn(html_iframe_element_get_width_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_iframe_element_set_width_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "height", get: unsafe { Bound::host_fn(html_iframe_element_get_height_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_iframe_element_set_height_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "contentDocument", get: unsafe { Bound::host_fn(html_iframe_element_get_content_document_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "contentWindow", get: unsafe { Bound::host_fn(html_iframe_element_get_content_window_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_iframe_element_get_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.src getter")?;
        impls::html_iframe_element::src(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_src::<E>) } }

fn html_iframe_element_set_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.src setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_iframe_element::set_src(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_set_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_iframe_element_set_src::<E>) } }

fn html_iframe_element_get_srcdoc<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.srcdoc getter")?;
        impls::html_iframe_element::srcdoc(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_srcdoc_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_srcdoc::<E>) } }

fn html_iframe_element_set_srcdoc<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.srcdoc setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_iframe_element::set_srcdoc(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_set_srcdoc_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_iframe_element_set_srcdoc::<E>) } }

fn html_iframe_element_get_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.name getter")?;
        impls::html_iframe_element::name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_name::<E>) } }

fn html_iframe_element_set_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.name setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_iframe_element::set_name(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_set_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_iframe_element_set_name::<E>) } }

fn html_iframe_element_get_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.width getter")?;
        impls::html_iframe_element::width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_width::<E>) } }

fn html_iframe_element_set_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.width setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_iframe_element::set_width(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_set_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_iframe_element_set_width::<E>) } }

fn html_iframe_element_get_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.height getter")?;
        impls::html_iframe_element::height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_height::<E>) } }

fn html_iframe_element_set_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.height setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_iframe_element::set_height(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_set_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_iframe_element_set_height::<E>) } }

fn html_iframe_element_get_content_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.contentDocument getter")?;
        impls::html_iframe_element::content_document(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_content_document_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_content_document::<E>) } }

fn html_iframe_element_get_content_window<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLIFrameElementClass::<E>::DEF, "HTMLIFrameElement.contentWindow getter")?;
        impls::html_iframe_element::content_window(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_iframe_element_get_content_window_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_iframe_element_get_content_window::<E>) } }

pub struct HTMLObjectElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLObjectElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLObjectElement",
        id: ClassId(28),
        last: ClassId(28),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLButtonElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLButtonElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLButtonElement",
        id: ClassId(29),
        last: ClassId(29),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLInputElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLInputElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLInputElement",
        id: ClassId(30),
        last: ClassId(30),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct HTMLScriptElementClass<E>(PhantomData<E>);

impl<E: Engine> HTMLScriptElementClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLScriptElement",
        id: ClassId(31),
        last: ClassId(31),
        parent: Some(&HTMLElementClass::<E>::DEF),
        attributes: &[
            Attribute { name: "src", get: unsafe { Bound::host_fn(html_script_element_get_src_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_script_element_set_src_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "type", get: unsafe { Bound::host_fn(html_script_element_get_type_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_script_element_set_type_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "async", get: unsafe { Bound::host_fn(html_script_element_get_async_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_script_element_set_async_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "defer", get: unsafe { Bound::host_fn(html_script_element_get_defer_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_script_element_set_defer_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "text", get: unsafe { Bound::host_fn(html_script_element_get_text_abi::<E>) }, set: Some(unsafe { Bound::host_fn(html_script_element_set_text_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn html_script_element_get_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.src getter")?;
        impls::html_script_element::src(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_get_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_script_element_get_src::<E>) } }

fn html_script_element_set_src<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.src setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_script_element::set_src(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_set_src_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_script_element_set_src::<E>) } }

fn html_script_element_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.type getter")?;
        impls::html_script_element::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_script_element_get_type::<E>) } }

fn html_script_element_set_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.type setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_script_element::set_type(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_set_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_script_element_set_type::<E>) } }

fn html_script_element_get_async<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.async getter")?;
        impls::html_script_element::r#async(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_get_async_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_script_element_get_async::<E>) } }

fn html_script_element_set_async<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.async setter")?;
        let value = e.to_boolean(value);
        impls::html_script_element::set_async(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_set_async_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_script_element_set_async::<E>) } }

fn html_script_element_get_defer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.defer getter")?;
        impls::html_script_element::defer(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_get_defer_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_script_element_get_defer::<E>) } }

fn html_script_element_set_defer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.defer setter")?;
        let value = e.to_boolean(value);
        impls::html_script_element::set_defer(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_set_defer_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_script_element_set_defer::<E>) } }

fn html_script_element_get_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.text getter")?;
        impls::html_script_element::text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_get_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_script_element_get_text::<E>) } }

fn html_script_element_set_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &HTMLScriptElementClass::<E>::DEF, "HTMLScriptElement.text setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::html_script_element::set_text(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_script_element_set_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, html_script_element_set_text::<E>) } }

pub struct DocumentClass<E>(PhantomData<E>);

impl<E: Engine> DocumentClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Document",
        id: ClassId(32),
        last: ClassId(33),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "implementation", get: unsafe { Bound::host_fn(document_get_implementation_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "URL", get: unsafe { Bound::host_fn(document_get_url_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "documentURI", get: unsafe { Bound::host_fn(document_get_document_uri_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "compatMode", get: unsafe { Bound::host_fn(document_get_compat_mode_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "characterSet", get: unsafe { Bound::host_fn(document_get_character_set_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "charset", get: unsafe { Bound::host_fn(document_get_charset_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "inputEncoding", get: unsafe { Bound::host_fn(document_get_input_encoding_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "contentType", get: unsafe { Bound::host_fn(document_get_content_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "doctype", get: unsafe { Bound::host_fn(document_get_doctype_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "documentElement", get: unsafe { Bound::host_fn(document_get_document_element_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "currentScript", get: unsafe { Bound::host_fn(document_get_current_script_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "location", get: unsafe { Bound::host_fn(document_get_location_abi::<E>) }, set: Some(unsafe { Bound::host_fn(document_set_location_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "cookie", get: unsafe { Bound::host_fn(document_get_cookie_abi::<E>) }, set: Some(unsafe { Bound::host_fn(document_set_cookie_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "body", get: unsafe { Bound::host_fn(document_get_body_abi::<E>) }, set: Some(unsafe { Bound::host_fn(document_set_body_abi::<E>) }), sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "head", get: unsafe { Bound::host_fn(document_get_head_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "readyState", get: unsafe { Bound::host_fn(document_get_ready_state_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "title", get: unsafe { Bound::host_fn(document_get_title_abi::<E>) }, set: Some(unsafe { Bound::host_fn(document_set_title_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "defaultView", get: unsafe { Bound::host_fn(document_get_default_view_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "children", get: unsafe { Bound::host_fn(document_get_children_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "firstElementChild", get: unsafe { Bound::host_fn(document_get_first_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastElementChild", get: unsafe { Bound::host_fn(document_get_last_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "childElementCount", get: unsafe { Bound::host_fn(document_get_child_element_count_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "styleSheets", get: unsafe { Bound::host_fn(document_get_style_sheets_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "hasFocus", length: 0, call: unsafe { Bound::host_fn(document_has_focus_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
            Operation { name: "createElement", length: 1, call: unsafe { Bound::host_fn(document_create_element_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createElementNS", length: 2, call: unsafe { Bound::host_fn(document_create_element_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createDocumentFragment", length: 0, call: unsafe { Bound::host_fn(document_create_document_fragment_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "createTextNode", length: 1, call: unsafe { Bound::host_fn(document_create_text_node_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createComment", length: 1, call: unsafe { Bound::host_fn(document_create_comment_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createProcessingInstruction", length: 2, call: unsafe { Bound::host_fn(document_create_processing_instruction_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createAttribute", length: 1, call: unsafe { Bound::host_fn(document_create_attribute_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createAttributeNS", length: 2, call: unsafe { Bound::host_fn(document_create_attribute_ns_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "getElementById", length: 1, call: unsafe { Bound::host_fn(document_get_element_by_id_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getElementsByTagName", length: 1, call: unsafe { Bound::host_fn(document_get_elements_by_tag_name_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getElementsByClassName", length: 1, call: unsafe { Bound::host_fn(document_get_elements_by_class_name_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "createEvent", length: 1, call: unsafe { Bound::host_fn(document_create_event_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "prepend", length: 0, call: unsafe { Bound::host_fn(document_prepend_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "append", length: 0, call: unsafe { Bound::host_fn(document_append_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "querySelector", length: 1, call: unsafe { Bound::host_fn(document_query_selector_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "querySelectorAll", length: 1, call: unsafe { Bound::host_fn(document_query_selector_all_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "write", length: 1, call: unsafe { Bound::host_fn(document_write_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn document_get_implementation<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.implementation getter")?;
        impls::document::implementation(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_implementation_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_implementation::<E>) } }

fn document_get_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.URL getter")?;
        impls::document::url(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_url::<E>) } }

fn document_get_document_uri<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.documentURI getter")?;
        impls::document::document_uri(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_document_uri_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_document_uri::<E>) } }

fn document_get_compat_mode<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.compatMode getter")?;
        impls::document::compat_mode(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_compat_mode_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_compat_mode::<E>) } }

fn document_get_character_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.characterSet getter")?;
        impls::document::character_set(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_character_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_character_set::<E>) } }

fn document_get_charset<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.charset getter")?;
        impls::document::charset(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_charset_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_charset::<E>) } }

fn document_get_input_encoding<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.inputEncoding getter")?;
        impls::document::input_encoding(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_input_encoding_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_input_encoding::<E>) } }

fn document_get_content_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.contentType getter")?;
        impls::document::content_type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_content_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_content_type::<E>) } }

fn document_get_doctype<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.doctype getter")?;
        impls::document::doctype(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_doctype_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_doctype::<E>) } }

fn document_get_document_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.documentElement getter")?;
        impls::document::document_element(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_document_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_document_element::<E>) } }

fn document_get_current_script<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.currentScript getter")?;
        impls::document::current_script(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_current_script_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_current_script::<E>) } }

fn document_get_location<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.location getter")?;
        impls::document::location(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_location_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_location::<E>) } }

fn document_set_location<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.location setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::document::set_location(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_set_location_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, document_set_location::<E>) } }

fn document_get_cookie<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.cookie getter")?;
        impls::document::cookie(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_cookie_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_cookie::<E>) } }

fn document_set_cookie<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.cookie setter")?;
        let value = cv::dom_string_null_empty(e, h, value)?;
        impls::document::set_cookie(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_set_cookie_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, document_set_cookie::<E>) } }

fn document_get_body<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.body getter")?;
        impls::document::body(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_body_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_body::<E>) } }

fn document_set_body<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.body setter")?;
        let value = cv::node_or_null(e, h, value, &ElementClass::<E>::DEF)?;
        impls::document::set_body(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_set_body_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, document_set_body::<E>) } }

fn document_get_head<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.head getter")?;
        impls::document::head(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_head_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_head::<E>) } }

fn document_get_ready_state<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.readyState getter")?;
        impls::document::ready_state(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_ready_state_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_ready_state::<E>) } }

fn document_get_title<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.title getter")?;
        impls::document::title(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_title_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_title::<E>) } }

fn document_set_title<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.title setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::document::set_title(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_set_title_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, document_set_title::<E>) } }

fn document_get_default_view<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.defaultView getter")?;
        impls::document::default_view(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_default_view_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_default_view::<E>) } }

fn document_get_children<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.children getter")?;
        impls::document::children(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_children_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_children::<E>) } }

fn document_get_first_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.firstElementChild getter")?;
        impls::document::first_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_first_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_first_element_child::<E>) } }

fn document_get_last_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.lastElementChild getter")?;
        impls::document::last_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_last_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_last_element_child::<E>) } }

fn document_get_child_element_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.childElementCount getter")?;
        impls::document::child_element_count(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_child_element_count_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_child_element_count::<E>) } }

fn document_get_style_sheets<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.styleSheets getter")?;
        impls::document::style_sheets(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_style_sheets_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_get_style_sheets::<E>) } }

fn document_has_focus<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.hasFocus")?;
        impls::document::has_focus(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_has_focus_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_has_focus::<E>) } }

fn document_create_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createElement")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::create_element(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_element::<E>) } }

fn document_create_element_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createElementNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::document::create_element_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_element_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_element_ns::<E>) } }

fn document_create_document_fragment<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createDocumentFragment")?;
        impls::document::create_document_fragment(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_document_fragment_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_document_fragment::<E>) } }

fn document_create_text_node<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createTextNode")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::create_text_node(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_text_node_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_text_node::<E>) } }

fn document_create_comment<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createComment")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::create_comment(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_comment_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_comment::<E>) } }

fn document_create_processing_instruction<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createProcessingInstruction")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::document::create_processing_instruction(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_processing_instruction_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_processing_instruction::<E>) } }

fn document_create_attribute<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createAttribute")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::create_attribute(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_attribute_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_attribute::<E>) } }

fn document_create_attribute_ns<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createAttributeNS")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::document::create_attribute_ns(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_attribute_ns_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_attribute_ns::<E>) } }

fn document_get_element_by_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.getElementById")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::get_element_by_id(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_element_by_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_get_element_by_id::<E>) } }

fn document_get_elements_by_tag_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.getElementsByTagName")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::get_elements_by_tag_name(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_elements_by_tag_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_get_elements_by_tag_name::<E>) } }

fn document_get_elements_by_class_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.getElementsByClassName")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::get_elements_by_class_name(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_get_elements_by_class_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_get_elements_by_class_name::<E>) } }

fn document_create_event<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.createEvent")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::create_event(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_create_event_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_create_event::<E>) } }

fn document_prepend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.prepend")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::document::prepend(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_prepend_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_prepend::<E>) } }

fn document_append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.append")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::document::append(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_append_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_append::<E>) } }

fn document_query_selector<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.querySelector")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::query_selector(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_query_selector_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_query_selector::<E>) } }

fn document_query_selector_all<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.querySelectorAll")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::query_selector_all(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_query_selector_all_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_query_selector_all::<E>) } }

fn document_write<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentClass::<E>::DEF, "Document.write")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document::write(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_write_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_write::<E>) } }

pub struct XMLDocumentClass<E>(PhantomData<E>);

impl<E: Engine> XMLDocumentClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "XMLDocument",
        id: ClassId(33),
        last: ClassId(33),
        parent: Some(&DocumentClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

pub struct DocumentFragmentClass<E>(PhantomData<E>);

impl<E: Engine> DocumentFragmentClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DocumentFragment",
        id: ClassId(34),
        last: ClassId(34),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "children", get: unsafe { Bound::host_fn(document_fragment_get_children_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "firstElementChild", get: unsafe { Bound::host_fn(document_fragment_get_first_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastElementChild", get: unsafe { Bound::host_fn(document_fragment_get_last_element_child_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "childElementCount", get: unsafe { Bound::host_fn(document_fragment_get_child_element_count_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "getElementById", length: 1, call: unsafe { Bound::host_fn(document_fragment_get_element_by_id_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "prepend", length: 0, call: unsafe { Bound::host_fn(document_fragment_prepend_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "append", length: 0, call: unsafe { Bound::host_fn(document_fragment_append_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "querySelector", length: 1, call: unsafe { Bound::host_fn(document_fragment_query_selector_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "querySelectorAll", length: 1, call: unsafe { Bound::host_fn(document_fragment_query_selector_all_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: Some(unsafe { Bound::host_fn(document_fragment_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn document_fragment_get_children<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.children getter")?;
        impls::document_fragment::children(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_get_children_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_fragment_get_children::<E>) } }

fn document_fragment_get_first_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.firstElementChild getter")?;
        impls::document_fragment::first_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_get_first_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_fragment_get_first_element_child::<E>) } }

fn document_fragment_get_last_element_child<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.lastElementChild getter")?;
        impls::document_fragment::last_element_child(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_get_last_element_child_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_fragment_get_last_element_child::<E>) } }

fn document_fragment_get_child_element_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.childElementCount getter")?;
        impls::document_fragment::child_element_count(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_get_child_element_count_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_fragment_get_child_element_count::<E>) } }

fn document_fragment_get_element_by_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.getElementById")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document_fragment::get_element_by_id(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_get_element_by_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_get_element_by_id::<E>) } }

fn document_fragment_prepend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.prepend")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::document_fragment::prepend(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_prepend_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_prepend::<E>) } }

fn document_fragment_append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.append")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(v); }
        impls::document_fragment::append(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_append_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_append::<E>) } }

fn document_fragment_query_selector<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.querySelector")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document_fragment::query_selector(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_query_selector_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_query_selector::<E>) } }

fn document_fragment_query_selector_all<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentFragmentClass::<E>::DEF, "DocumentFragment.querySelectorAll")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::document_fragment::query_selector_all(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_query_selector_all_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_query_selector_all::<E>) } }

fn document_fragment_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::document_fragment::constructor(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_fragment_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, document_fragment_constructor::<E>) } }

pub struct CharacterDataClass<E>(PhantomData<E>);

impl<E: Engine> CharacterDataClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CharacterData",
        id: ClassId(35),
        last: ClassId(38),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "data", get: unsafe { Bound::host_fn(character_data_get_data_abi::<E>) }, set: Some(unsafe { Bound::host_fn(character_data_set_data_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "length", get: unsafe { Bound::host_fn(character_data_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "previousElementSibling", get: unsafe { Bound::host_fn(character_data_get_previous_element_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nextElementSibling", get: unsafe { Bound::host_fn(character_data_get_next_element_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "substringData", length: 2, call: unsafe { Bound::host_fn(character_data_substring_data_abi::<E>) }, sig: Signature { args: &[IdlType::Number, IdlType::Number], result: IdlType::String, effects: Effects::THROWS } },
            Operation { name: "appendData", length: 1, call: unsafe { Bound::host_fn(character_data_append_data_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "insertData", length: 2, call: unsafe { Bound::host_fn(character_data_insert_data_abi::<E>) }, sig: Signature { args: &[IdlType::Number, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "deleteData", length: 2, call: unsafe { Bound::host_fn(character_data_delete_data_abi::<E>) }, sig: Signature { args: &[IdlType::Number, IdlType::Number], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "replaceData", length: 3, call: unsafe { Bound::host_fn(character_data_replace_data_abi::<E>) }, sig: Signature { args: &[IdlType::Number, IdlType::Number, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "remove", length: 0, call: unsafe { Bound::host_fn(character_data_remove_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn character_data_get_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.data getter")?;
        impls::character_data::data(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_get_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, character_data_get_data::<E>) } }

fn character_data_set_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.data setter")?;
        let value = cv::dom_string_null_empty(e, h, value)?;
        impls::character_data::set_data(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_set_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, character_data_set_data::<E>) } }

fn character_data_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.length getter")?;
        impls::character_data::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, character_data_get_length::<E>) } }

fn character_data_get_previous_element_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.previousElementSibling getter")?;
        impls::character_data::previous_element_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_get_previous_element_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, character_data_get_previous_element_sibling::<E>) } }

fn character_data_get_next_element_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.nextElementSibling getter")?;
        impls::character_data::next_element_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_get_next_element_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, character_data_get_next_element_sibling::<E>) } }

fn character_data_substring_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.substringData")?;
        cv::need(e, args, 2)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::to_uint32(e, h, cv::arg::<E>(args, 1))?;
        impls::character_data::substring_data(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_substring_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_substring_data::<E>) } }

fn character_data_append_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.appendData")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::character_data::append_data(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_append_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_append_data::<E>) } }

fn character_data_insert_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.insertData")?;
        cv::need(e, args, 2)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::character_data::insert_data(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_insert_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_insert_data::<E>) } }

fn character_data_delete_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.deleteData")?;
        cv::need(e, args, 2)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::to_uint32(e, h, cv::arg::<E>(args, 1))?;
        impls::character_data::delete_data(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_delete_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_delete_data::<E>) } }

fn character_data_replace_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.replaceData")?;
        cv::need(e, args, 3)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::to_uint32(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string(e, h, cv::arg::<E>(args, 2))?;
        impls::character_data::replace_data(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_replace_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_replace_data::<E>) } }

fn character_data_remove<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &CharacterDataClass::<E>::DEF, "CharacterData.remove")?;
        impls::character_data::remove(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn character_data_remove_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, character_data_remove::<E>) } }

pub struct TextClass<E>(PhantomData<E>);

impl<E: Engine> TextClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Text",
        id: ClassId(36),
        last: ClassId(36),
        parent: Some(&CharacterDataClass::<E>::DEF),
        attributes: &[
            Attribute { name: "wholeText", get: unsafe { Bound::host_fn(text_get_whole_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "splitText", length: 1, call: unsafe { Bound::host_fn(text_split_text_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: Some(unsafe { Bound::host_fn(text_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn text_get_whole_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &TextClass::<E>::DEF, "Text.wholeText getter")?;
        impls::text::whole_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_get_whole_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, text_get_whole_text::<E>) } }

fn text_split_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &TextClass::<E>::DEF, "Text.splitText")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::text::split_text(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_split_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_split_text::<E>) } }

fn text_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::dom_string_or(e, h, cv::arg::<E>(args, 0), b"")?;
        impls::text::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_constructor::<E>) } }

pub struct CommentClass<E>(PhantomData<E>);

impl<E: Engine> CommentClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Comment",
        id: ClassId(37),
        last: ClassId(37),
        parent: Some(&CharacterDataClass::<E>::DEF),
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: Some(unsafe { Bound::host_fn(comment_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn comment_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::dom_string_or(e, h, cv::arg::<E>(args, 0), b"")?;
        impls::comment::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn comment_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, comment_constructor::<E>) } }

pub struct ProcessingInstructionClass<E>(PhantomData<E>);

impl<E: Engine> ProcessingInstructionClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ProcessingInstruction",
        id: ClassId(38),
        last: ClassId(38),
        parent: Some(&CharacterDataClass::<E>::DEF),
        attributes: &[
            Attribute { name: "target", get: unsafe { Bound::host_fn(processing_instruction_get_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn processing_instruction_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &ProcessingInstructionClass::<E>::DEF, "ProcessingInstruction.target getter")?;
        impls::processing_instruction::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn processing_instruction_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, processing_instruction_get_target::<E>) } }

pub struct DocumentTypeClass<E>(PhantomData<E>);

impl<E: Engine> DocumentTypeClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DocumentType",
        id: ClassId(39),
        last: ClassId(39),
        parent: Some(&NodeClass::<E>::DEF),
        attributes: &[
            Attribute { name: "name", get: unsafe { Bound::host_fn(document_type_get_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "publicId", get: unsafe { Bound::host_fn(document_type_get_public_id_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "systemId", get: unsafe { Bound::host_fn(document_type_get_system_id_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: None,
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn document_type_get_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentTypeClass::<E>::DEF, "DocumentType.name getter")?;
        impls::document_type::name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_type_get_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_type_get_name::<E>) } }

fn document_type_get_public_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentTypeClass::<E>::DEF, "DocumentType.publicId getter")?;
        impls::document_type::public_id(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_type_get_public_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_type_get_public_id::<E>) } }

fn document_type_get_system_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_node(e, h, this, &DocumentTypeClass::<E>::DEF, "DocumentType.systemId getter")?;
        impls::document_type::system_id(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn document_type_get_system_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, document_type_get_system_id::<E>) } }

pub struct WorkerClass<E>(PhantomData<E>);

impl<E: Engine> WorkerClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Worker",
        id: ClassId(40),
        last: ClassId(40),
        parent: Some(&EventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "onmessage", get: unsafe { Bound::host_fn(worker_get_onmessage_abi::<E>) }, set: Some(unsafe { Bound::host_fn(worker_set_onmessage_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onmessageerror", get: unsafe { Bound::host_fn(worker_get_onmessageerror_abi::<E>) }, set: Some(unsafe { Bound::host_fn(worker_set_onmessageerror_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onerror", get: unsafe { Bound::host_fn(worker_get_onerror_abi::<E>) }, set: Some(unsafe { Bound::host_fn(worker_set_onerror_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "terminate", length: 0, call: unsafe { Bound::host_fn(worker_terminate_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "postMessage", length: 1, call: unsafe { Bound::host_fn(worker_post_message_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::Undefined, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(worker_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn worker_get_onmessage<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onmessage getter")?;
        impls::worker::onmessage(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_get_onmessage_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, worker_get_onmessage::<E>) } }

fn worker_set_onmessage<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onmessage setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::worker::set_onmessage(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_set_onmessage_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, worker_set_onmessage::<E>) } }

fn worker_get_onmessageerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onmessageerror getter")?;
        impls::worker::onmessageerror(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_get_onmessageerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, worker_get_onmessageerror::<E>) } }

fn worker_set_onmessageerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onmessageerror setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::worker::set_onmessageerror(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_set_onmessageerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, worker_set_onmessageerror::<E>) } }

fn worker_get_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onerror getter")?;
        impls::worker::onerror(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_get_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, worker_get_onerror::<E>) } }

fn worker_set_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.onerror setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::worker::set_onerror(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_set_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, worker_set_onerror::<E>) } }

fn worker_terminate<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.terminate")?;
        impls::worker::terminate(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_terminate_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, worker_terminate::<E>) } }

fn worker_post_message<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WorkerClass::<E>::DEF, "Worker.postMessage")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::worker::post_message(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_post_message_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, worker_post_message::<E>) } }

fn worker_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::worker::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn worker_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, worker_constructor::<E>) } }

pub struct XMLHttpRequestEventTargetClass<E>(PhantomData<E>);

impl<E: Engine> XMLHttpRequestEventTargetClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "XMLHttpRequestEventTarget",
        id: ClassId(41),
        last: ClassId(42),
        parent: Some(&EventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "onloadstart", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onloadstart_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onloadstart_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onprogress", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onprogress_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onprogress_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onabort", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onabort_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onabort_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onerror", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onerror_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onerror_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onload", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onload_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onload_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "ontimeout", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_ontimeout_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_ontimeout_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "onloadend", get: unsafe { Bound::host_fn(xml_http_request_event_target_get_onloadend_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_event_target_set_onloadend_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn xml_http_request_event_target_get_onloadstart<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onloadstart getter")?;
        impls::xml_http_request_event_target::onloadstart(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onloadstart_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onloadstart::<E>) } }

fn xml_http_request_event_target_set_onloadstart<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onloadstart setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onloadstart(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onloadstart_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onloadstart::<E>) } }

fn xml_http_request_event_target_get_onprogress<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onprogress getter")?;
        impls::xml_http_request_event_target::onprogress(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onprogress_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onprogress::<E>) } }

fn xml_http_request_event_target_set_onprogress<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onprogress setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onprogress(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onprogress_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onprogress::<E>) } }

fn xml_http_request_event_target_get_onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onabort getter")?;
        impls::xml_http_request_event_target::onabort(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onabort_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onabort::<E>) } }

fn xml_http_request_event_target_set_onabort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onabort setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onabort(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onabort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onabort::<E>) } }

fn xml_http_request_event_target_get_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onerror getter")?;
        impls::xml_http_request_event_target::onerror(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onerror::<E>) } }

fn xml_http_request_event_target_set_onerror<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onerror setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onerror(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onerror_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onerror::<E>) } }

fn xml_http_request_event_target_get_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onload getter")?;
        impls::xml_http_request_event_target::onload(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onload::<E>) } }

fn xml_http_request_event_target_set_onload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onload setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onload(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onload_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onload::<E>) } }

fn xml_http_request_event_target_get_ontimeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.ontimeout getter")?;
        impls::xml_http_request_event_target::ontimeout(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_ontimeout_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_ontimeout::<E>) } }

fn xml_http_request_event_target_set_ontimeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.ontimeout setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_ontimeout(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_ontimeout_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_ontimeout::<E>) } }

fn xml_http_request_event_target_get_onloadend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onloadend getter")?;
        impls::xml_http_request_event_target::onloadend(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_get_onloadend_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_event_target_get_onloadend::<E>) } }

fn xml_http_request_event_target_set_onloadend<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestEventTargetClass::<E>::DEF, "XMLHttpRequestEventTarget.onloadend setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request_event_target::set_onloadend(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_event_target_set_onloadend_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_event_target_set_onloadend::<E>) } }

pub struct XMLHttpRequestClass<E>(PhantomData<E>);

impl<E: Engine> XMLHttpRequestClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "XMLHttpRequest",
        id: ClassId(42),
        last: ClassId(42),
        parent: Some(&XMLHttpRequestEventTargetClass::<E>::DEF),
        attributes: &[
            Attribute { name: "onreadystatechange", get: unsafe { Bound::host_fn(xml_http_request_get_onreadystatechange_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_set_onreadystatechange_abi::<E>) }), sig: AttributeSig { ty: IdlType::Callback, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "readyState", get: unsafe { Bound::host_fn(xml_http_request_get_ready_state_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "timeout", get: unsafe { Bound::host_fn(xml_http_request_get_timeout_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_set_timeout_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "withCredentials", get: unsafe { Bound::host_fn(xml_http_request_get_with_credentials_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_set_with_credentials_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "responseURL", get: unsafe { Bound::host_fn(xml_http_request_get_response_url_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "status", get: unsafe { Bound::host_fn(xml_http_request_get_status_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "statusText", get: unsafe { Bound::host_fn(xml_http_request_get_status_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "responseType", get: unsafe { Bound::host_fn(xml_http_request_get_response_type_abi::<E>) }, set: Some(unsafe { Bound::host_fn(xml_http_request_set_response_type_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "response", get: unsafe { Bound::host_fn(xml_http_request_get_response_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "responseText", get: unsafe { Bound::host_fn(xml_http_request_get_response_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "open", length: 2, call: unsafe { Bound::host_fn(xml_http_request_open_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setRequestHeader", length: 2, call: unsafe { Bound::host_fn(xml_http_request_set_request_header_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "send", length: 0, call: unsafe { Bound::host_fn(xml_http_request_send_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "abort", length: 0, call: unsafe { Bound::host_fn(xml_http_request_abort_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
            Operation { name: "getResponseHeader", length: 1, call: unsafe { Bound::host_fn(xml_http_request_get_response_header_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getAllResponseHeaders", length: 0, call: unsafe { Bound::host_fn(xml_http_request_get_all_response_headers_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
            Operation { name: "overrideMimeType", length: 1, call: unsafe { Bound::host_fn(xml_http_request_override_mime_type_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[
            Constant { name: "UNSENT", value: 0.0 },
            Constant { name: "OPENED", value: 1.0 },
            Constant { name: "HEADERS_RECEIVED", value: 2.0 },
            Constant { name: "LOADING", value: 3.0 },
            Constant { name: "DONE", value: 4.0 },
        ],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(xml_http_request_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn xml_http_request_get_onreadystatechange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.onreadystatechange getter")?;
        impls::xml_http_request::onreadystatechange(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_onreadystatechange_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_onreadystatechange::<E>) } }

fn xml_http_request_set_onreadystatechange<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.onreadystatechange setter")?;
        let value = cv::event_handler::<E>(e, value);
        impls::xml_http_request::set_onreadystatechange(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_set_onreadystatechange_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_set_onreadystatechange::<E>) } }

fn xml_http_request_get_ready_state<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.readyState getter")?;
        impls::xml_http_request::ready_state(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_ready_state_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_ready_state::<E>) } }

fn xml_http_request_get_timeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.timeout getter")?;
        impls::xml_http_request::timeout(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_timeout_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_timeout::<E>) } }

fn xml_http_request_set_timeout<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.timeout setter")?;
        let value = cv::to_uint32(e, h, value)?;
        impls::xml_http_request::set_timeout(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_set_timeout_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_set_timeout::<E>) } }

fn xml_http_request_get_with_credentials<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.withCredentials getter")?;
        impls::xml_http_request::with_credentials(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_with_credentials_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_with_credentials::<E>) } }

fn xml_http_request_set_with_credentials<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.withCredentials setter")?;
        let value = e.to_boolean(value);
        impls::xml_http_request::set_with_credentials(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_set_with_credentials_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_set_with_credentials::<E>) } }

fn xml_http_request_get_response_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.responseURL getter")?;
        impls::xml_http_request::response_url(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_response_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_response_url::<E>) } }

fn xml_http_request_get_status<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.status getter")?;
        impls::xml_http_request::status(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_status_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_status::<E>) } }

fn xml_http_request_get_status_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.statusText getter")?;
        impls::xml_http_request::status_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_status_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_status_text::<E>) } }

fn xml_http_request_get_response_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.responseType getter")?;
        impls::xml_http_request::response_type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_response_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_response_type::<E>) } }

fn xml_http_request_set_response_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.responseType setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::xml_http_request::set_response_type(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_set_response_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, xml_http_request_set_response_type::<E>) } }

fn xml_http_request_get_response<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.response getter")?;
        impls::xml_http_request::response(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_response_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_response::<E>) } }

fn xml_http_request_get_response_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.responseText getter")?;
        impls::xml_http_request::response_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_response_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, xml_http_request_get_response_text::<E>) } }

fn xml_http_request_open<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.open")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::usv_string(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::arg::<E>(args, 2);
        impls::xml_http_request::open(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_open_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_open::<E>) } }

fn xml_http_request_set_request_header<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.setRequestHeader")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::xml_http_request::set_request_header(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_set_request_header_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_set_request_header::<E>) } }

fn xml_http_request_send<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.send")?;
        let a0 = cv::any_or_null::<E>(e, cv::arg::<E>(args, 0));
        impls::xml_http_request::send(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_send_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_send::<E>) } }

fn xml_http_request_abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.abort")?;
        impls::xml_http_request::abort(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_abort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_abort::<E>) } }

fn xml_http_request_get_response_header<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.getResponseHeader")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::xml_http_request::get_response_header(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_response_header_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_get_response_header::<E>) } }

fn xml_http_request_get_all_response_headers<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.getAllResponseHeaders")?;
        impls::xml_http_request::get_all_response_headers(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_get_all_response_headers_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_get_all_response_headers::<E>) } }

fn xml_http_request_override_mime_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &XMLHttpRequestClass::<E>::DEF, "XMLHttpRequest.overrideMimeType")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::xml_http_request::override_mime_type(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_override_mime_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_override_mime_type::<E>) } }

fn xml_http_request_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::xml_http_request::constructor(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn xml_http_request_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, xml_http_request_constructor::<E>) } }

pub struct DOMExceptionClass<E>(PhantomData<E>);

impl<E: Engine> DOMExceptionClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMException",
        id: ClassId(43),
        last: ClassId(43),
        parent: None,
        attributes: &[
            Attribute { name: "name", get: unsafe { Bound::host_fn(dom_exception_get_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "message", get: unsafe { Bound::host_fn(dom_exception_get_message_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "code", get: unsafe { Bound::host_fn(dom_exception_get_code_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[
            Constant { name: "INDEX_SIZE_ERR", value: 1.0 },
            Constant { name: "DOMSTRING_SIZE_ERR", value: 2.0 },
            Constant { name: "HIERARCHY_REQUEST_ERR", value: 3.0 },
            Constant { name: "WRONG_DOCUMENT_ERR", value: 4.0 },
            Constant { name: "INVALID_CHARACTER_ERR", value: 5.0 },
            Constant { name: "NO_DATA_ALLOWED_ERR", value: 6.0 },
            Constant { name: "NO_MODIFICATION_ALLOWED_ERR", value: 7.0 },
            Constant { name: "NOT_FOUND_ERR", value: 8.0 },
            Constant { name: "NOT_SUPPORTED_ERR", value: 9.0 },
            Constant { name: "INUSE_ATTRIBUTE_ERR", value: 10.0 },
            Constant { name: "INVALID_STATE_ERR", value: 11.0 },
            Constant { name: "SYNTAX_ERR", value: 12.0 },
            Constant { name: "INVALID_MODIFICATION_ERR", value: 13.0 },
            Constant { name: "NAMESPACE_ERR", value: 14.0 },
            Constant { name: "INVALID_ACCESS_ERR", value: 15.0 },
            Constant { name: "VALIDATION_ERR", value: 16.0 },
            Constant { name: "TYPE_MISMATCH_ERR", value: 17.0 },
            Constant { name: "SECURITY_ERR", value: 18.0 },
            Constant { name: "NETWORK_ERR", value: 19.0 },
            Constant { name: "ABORT_ERR", value: 20.0 },
            Constant { name: "URL_MISMATCH_ERR", value: 21.0 },
            Constant { name: "QUOTA_EXCEEDED_ERR", value: 22.0 },
            Constant { name: "TIMEOUT_ERR", value: 23.0 },
            Constant { name: "INVALID_NODE_TYPE_ERR", value: 24.0 },
            Constant { name: "DATA_CLONE_ERR", value: 25.0 },
        ],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(dom_exception_constructor_abi::<E>) }),
        length: 0,
        error_prototype: true,
    };
}

fn dom_exception_get_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMExceptionClass::<E>::DEF, "DOMException.name getter")?;
        impls::dom_exception::name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_exception_get_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_exception_get_name::<E>) } }

fn dom_exception_get_message<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMExceptionClass::<E>::DEF, "DOMException.message getter")?;
        impls::dom_exception::message(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_exception_get_message_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_exception_get_message::<E>) } }

fn dom_exception_get_code<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMExceptionClass::<E>::DEF, "DOMException.code getter")?;
        impls::dom_exception::code(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_exception_get_code_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_exception_get_code::<E>) } }

fn dom_exception_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::dom_string_or(e, h, cv::arg::<E>(args, 0), b"")?;
        let a1 = cv::dom_string_or(e, h, cv::arg::<E>(args, 1), b"Error")?;
        impls::dom_exception::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_exception_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_exception_constructor::<E>) } }

pub struct EventClass<E>(PhantomData<E>);

impl<E: Engine> EventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Event",
        id: ClassId(44),
        last: ClassId(49),
        parent: None,
        attributes: &[
            Attribute { name: "type", get: unsafe { Bound::host_fn(event_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "target", get: unsafe { Bound::host_fn(event_get_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "srcElement", get: unsafe { Bound::host_fn(event_get_src_element_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "currentTarget", get: unsafe { Bound::host_fn(event_get_current_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "eventPhase", get: unsafe { Bound::host_fn(event_get_event_phase_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cancelBubble", get: unsafe { Bound::host_fn(event_get_cancel_bubble_abi::<E>) }, set: Some(unsafe { Bound::host_fn(event_set_cancel_bubble_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "bubbles", get: unsafe { Bound::host_fn(event_get_bubbles_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cancelable", get: unsafe { Bound::host_fn(event_get_cancelable_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "returnValue", get: unsafe { Bound::host_fn(event_get_return_value_abi::<E>) }, set: Some(unsafe { Bound::host_fn(event_set_return_value_abi::<E>) }), sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "defaultPrevented", get: unsafe { Bound::host_fn(event_get_default_prevented_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "composed", get: unsafe { Bound::host_fn(event_get_composed_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "isTrusted", get: unsafe { Bound::host_fn(event_get_is_trusted_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "timeStamp", get: unsafe { Bound::host_fn(event_get_time_stamp_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "composedPath", length: 0, call: unsafe { Bound::host_fn(event_composed_path_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::NONE } },
            Operation { name: "stopPropagation", length: 0, call: unsafe { Bound::host_fn(event_stop_propagation_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "stopImmediatePropagation", length: 0, call: unsafe { Bound::host_fn(event_stop_immediate_propagation_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "preventDefault", length: 0, call: unsafe { Bound::host_fn(event_prevent_default_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "initEvent", length: 1, call: unsafe { Bound::host_fn(event_init_event_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Boolean, IdlType::Boolean], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[
            Constant { name: "NONE", value: 0.0 },
            Constant { name: "CAPTURING_PHASE", value: 1.0 },
            Constant { name: "AT_TARGET", value: 2.0 },
            Constant { name: "BUBBLING_PHASE", value: 3.0 },
        ],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn event_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.type getter")?;
        impls::event::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_type::<E>) } }

fn event_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.target getter")?;
        impls::event::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_target::<E>) } }

fn event_get_src_element<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.srcElement getter")?;
        impls::event::src_element(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_src_element_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_src_element::<E>) } }

fn event_get_current_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.currentTarget getter")?;
        impls::event::current_target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_current_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_current_target::<E>) } }

fn event_get_event_phase<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.eventPhase getter")?;
        impls::event::event_phase(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_event_phase_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_event_phase::<E>) } }

fn event_get_cancel_bubble<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.cancelBubble getter")?;
        impls::event::cancel_bubble(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_cancel_bubble_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_cancel_bubble::<E>) } }

fn event_set_cancel_bubble<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.cancelBubble setter")?;
        let value = e.to_boolean(value);
        impls::event::set_cancel_bubble(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_set_cancel_bubble_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, event_set_cancel_bubble::<E>) } }

fn event_get_bubbles<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.bubbles getter")?;
        impls::event::bubbles(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_bubbles_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_bubbles::<E>) } }

fn event_get_cancelable<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.cancelable getter")?;
        impls::event::cancelable(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_cancelable_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_cancelable::<E>) } }

fn event_get_return_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.returnValue getter")?;
        impls::event::return_value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_return_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_return_value::<E>) } }

fn event_set_return_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.returnValue setter")?;
        let value = e.to_boolean(value);
        impls::event::set_return_value(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_set_return_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, event_set_return_value::<E>) } }

fn event_get_default_prevented<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.defaultPrevented getter")?;
        impls::event::default_prevented(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_default_prevented_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_default_prevented::<E>) } }

fn event_get_composed<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.composed getter")?;
        impls::event::composed(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_composed_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_composed::<E>) } }

fn event_get_is_trusted<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.isTrusted getter")?;
        impls::event::is_trusted(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_is_trusted_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_is_trusted::<E>) } }

fn event_get_time_stamp<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.timeStamp getter")?;
        impls::event::time_stamp(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_get_time_stamp_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, event_get_time_stamp::<E>) } }

fn event_composed_path<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.composedPath")?;
        impls::event::composed_path(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_composed_path_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_composed_path::<E>) } }

fn event_stop_propagation<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.stopPropagation")?;
        impls::event::stop_propagation(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_stop_propagation_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_stop_propagation::<E>) } }

fn event_stop_immediate_propagation<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.stopImmediatePropagation")?;
        impls::event::stop_immediate_propagation(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_stop_immediate_propagation_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_stop_immediate_propagation::<E>) } }

fn event_prevent_default<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.preventDefault")?;
        impls::event::prevent_default(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_prevent_default_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_prevent_default::<E>) } }

fn event_init_event<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &EventClass::<E>::DEF, "Event.initEvent")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::boolean_or(e, cv::arg::<E>(args, 1), false);
        let a2 = cv::boolean_or(e, cv::arg::<E>(args, 2), false);
        impls::event::init_event(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_init_event_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_init_event::<E>) } }

fn event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, event_constructor::<E>) } }

pub struct MediaQueryListEventClass<E>(PhantomData<E>);

impl<E: Engine> MediaQueryListEventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MediaQueryListEvent",
        id: ClassId(45),
        last: ClassId(45),
        parent: Some(&EventClass::<E>::DEF),
        attributes: &[
            Attribute { name: "media", get: unsafe { Bound::host_fn(media_query_list_event_get_media_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "matches", get: unsafe { Bound::host_fn(media_query_list_event_get_matches_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(media_query_list_event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn media_query_list_event_get_media<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListEventClass::<E>::DEF, "MediaQueryListEvent.media getter")?;
        impls::media_query_list_event::media(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_event_get_media_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_query_list_event_get_media::<E>) } }

fn media_query_list_event_get_matches<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MediaQueryListEventClass::<E>::DEF, "MediaQueryListEvent.matches getter")?;
        impls::media_query_list_event::matches(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_event_get_matches_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, media_query_list_event_get_matches::<E>) } }

fn media_query_list_event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::media_query_list_event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn media_query_list_event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, media_query_list_event_constructor::<E>) } }

pub struct CustomEventClass<E>(PhantomData<E>);

impl<E: Engine> CustomEventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "CustomEvent",
        id: ClassId(46),
        last: ClassId(46),
        parent: Some(&EventClass::<E>::DEF),
        attributes: &[
            Attribute { name: "detail", get: unsafe { Bound::host_fn(custom_event_get_detail_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "initCustomEvent", length: 1, call: unsafe { Bound::host_fn(custom_event_init_custom_event_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Boolean, IdlType::Boolean, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(custom_event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn custom_event_get_detail<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CustomEventClass::<E>::DEF, "CustomEvent.detail getter")?;
        impls::custom_event::detail(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn custom_event_get_detail_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, custom_event_get_detail::<E>) } }

fn custom_event_init_custom_event<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CustomEventClass::<E>::DEF, "CustomEvent.initCustomEvent")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::boolean_or(e, cv::arg::<E>(args, 1), false);
        let a2 = cv::boolean_or(e, cv::arg::<E>(args, 2), false);
        let a3 = cv::any_or_null::<E>(e, cv::arg::<E>(args, 3));
        impls::custom_event::init_custom_event(e, h, this, a0, a1, a2, a3)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn custom_event_init_custom_event_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, custom_event_init_custom_event::<E>) } }

fn custom_event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::custom_event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn custom_event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, custom_event_constructor::<E>) } }

pub struct MessageEventClass<E>(PhantomData<E>);

impl<E: Engine> MessageEventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MessageEvent",
        id: ClassId(47),
        last: ClassId(47),
        parent: Some(&EventClass::<E>::DEF),
        attributes: &[
            Attribute { name: "data", get: unsafe { Bound::host_fn(message_event_get_data_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "origin", get: unsafe { Bound::host_fn(message_event_get_origin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lastEventId", get: unsafe { Bound::host_fn(message_event_get_last_event_id_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "source", get: unsafe { Bound::host_fn(message_event_get_source_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ports", get: unsafe { Bound::host_fn(message_event_get_ports_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(message_event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn message_event_get_data<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MessageEventClass::<E>::DEF, "MessageEvent.data getter")?;
        impls::message_event::data(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_get_data_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, message_event_get_data::<E>) } }

fn message_event_get_origin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MessageEventClass::<E>::DEF, "MessageEvent.origin getter")?;
        impls::message_event::origin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_get_origin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, message_event_get_origin::<E>) } }

fn message_event_get_last_event_id<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MessageEventClass::<E>::DEF, "MessageEvent.lastEventId getter")?;
        impls::message_event::last_event_id(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_get_last_event_id_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, message_event_get_last_event_id::<E>) } }

fn message_event_get_source<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MessageEventClass::<E>::DEF, "MessageEvent.source getter")?;
        impls::message_event::source(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_get_source_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, message_event_get_source::<E>) } }

fn message_event_get_ports<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MessageEventClass::<E>::DEF, "MessageEvent.ports getter")?;
        impls::message_event::ports(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_get_ports_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, message_event_get_ports::<E>) } }

fn message_event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::message_event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn message_event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, message_event_constructor::<E>) } }

pub struct ErrorEventClass<E>(PhantomData<E>);

impl<E: Engine> ErrorEventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ErrorEvent",
        id: ClassId(48),
        last: ClassId(48),
        parent: Some(&EventClass::<E>::DEF),
        attributes: &[
            Attribute { name: "message", get: unsafe { Bound::host_fn(error_event_get_message_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "filename", get: unsafe { Bound::host_fn(error_event_get_filename_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "lineno", get: unsafe { Bound::host_fn(error_event_get_lineno_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "colno", get: unsafe { Bound::host_fn(error_event_get_colno_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "error", get: unsafe { Bound::host_fn(error_event_get_error_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(error_event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn error_event_get_message<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ErrorEventClass::<E>::DEF, "ErrorEvent.message getter")?;
        impls::error_event::message(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_get_message_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, error_event_get_message::<E>) } }

fn error_event_get_filename<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ErrorEventClass::<E>::DEF, "ErrorEvent.filename getter")?;
        impls::error_event::filename(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_get_filename_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, error_event_get_filename::<E>) } }

fn error_event_get_lineno<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ErrorEventClass::<E>::DEF, "ErrorEvent.lineno getter")?;
        impls::error_event::lineno(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_get_lineno_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, error_event_get_lineno::<E>) } }

fn error_event_get_colno<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ErrorEventClass::<E>::DEF, "ErrorEvent.colno getter")?;
        impls::error_event::colno(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_get_colno_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, error_event_get_colno::<E>) } }

fn error_event_get_error<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ErrorEventClass::<E>::DEF, "ErrorEvent.error getter")?;
        impls::error_event::error(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_get_error_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, error_event_get_error::<E>) } }

fn error_event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::error_event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn error_event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, error_event_constructor::<E>) } }

pub struct ProgressEventClass<E>(PhantomData<E>);

impl<E: Engine> ProgressEventClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ProgressEvent",
        id: ClassId(49),
        last: ClassId(49),
        parent: Some(&EventClass::<E>::DEF),
        attributes: &[
            Attribute { name: "lengthComputable", get: unsafe { Bound::host_fn(progress_event_get_length_computable_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "loaded", get: unsafe { Bound::host_fn(progress_event_get_loaded_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "total", get: unsafe { Bound::host_fn(progress_event_get_total_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(progress_event_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn progress_event_get_length_computable<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ProgressEventClass::<E>::DEF, "ProgressEvent.lengthComputable getter")?;
        impls::progress_event::length_computable(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn progress_event_get_length_computable_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, progress_event_get_length_computable::<E>) } }

fn progress_event_get_loaded<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ProgressEventClass::<E>::DEF, "ProgressEvent.loaded getter")?;
        impls::progress_event::loaded(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn progress_event_get_loaded_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, progress_event_get_loaded::<E>) } }

fn progress_event_get_total<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ProgressEventClass::<E>::DEF, "ProgressEvent.total getter")?;
        impls::progress_event::total(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn progress_event_get_total_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, progress_event_get_total::<E>) } }

fn progress_event_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::progress_event::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn progress_event_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, progress_event_constructor::<E>) } }

pub struct AbortControllerClass<E>(PhantomData<E>);

impl<E: Engine> AbortControllerClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "AbortController",
        id: ClassId(50),
        last: ClassId(50),
        parent: None,
        attributes: &[
            Attribute { name: "signal", get: unsafe { Bound::host_fn(abort_controller_get_signal_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "abort", length: 0, call: unsafe { Bound::host_fn(abort_controller_abort_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(abort_controller_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn abort_controller_get_signal<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortControllerClass::<E>::DEF, "AbortController.signal getter")?;
        impls::abort_controller::signal(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_controller_get_signal_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, abort_controller_get_signal::<E>) } }

fn abort_controller_abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &AbortControllerClass::<E>::DEF, "AbortController.abort")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::abort_controller::abort(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_controller_abort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_controller_abort::<E>) } }

fn abort_controller_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::abort_controller::constructor(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn abort_controller_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, abort_controller_constructor::<E>) } }

pub struct DOMImplementationClass<E>(PhantomData<E>);

impl<E: Engine> DOMImplementationClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMImplementation",
        id: ClassId(51),
        last: ClassId(51),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "createDocumentType", length: 3, call: unsafe { Bound::host_fn(dom_implementation_create_document_type_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String, IdlType::String], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createDocument", length: 2, call: unsafe { Bound::host_fn(dom_implementation_create_document_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString, IdlType::String, IdlType::Any], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "createHTMLDocument", length: 0, call: unsafe { Bound::host_fn(dom_implementation_create_html_document_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "hasFeature", length: 0, call: unsafe { Bound::host_fn(dom_implementation_has_feature_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn dom_implementation_create_document_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMImplementationClass::<E>::DEF, "DOMImplementation.createDocumentType")?;
        cv::need(e, args, 3)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string(e, h, cv::arg::<E>(args, 2))?;
        impls::dom_implementation::create_document_type(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_implementation_create_document_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_implementation_create_document_type::<E>) } }

fn dom_implementation_create_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMImplementationClass::<E>::DEF, "DOMImplementation.createDocument")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string_null_empty(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::arg::<E>(args, 2);
        impls::dom_implementation::create_document(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_implementation_create_document_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_implementation_create_document::<E>) } }

fn dom_implementation_create_html_document<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMImplementationClass::<E>::DEF, "DOMImplementation.createHTMLDocument")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::dom_implementation::create_html_document(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_implementation_create_html_document_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_implementation_create_html_document::<E>) } }

fn dom_implementation_has_feature<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMImplementationClass::<E>::DEF, "DOMImplementation.hasFeature")?;
        impls::dom_implementation::has_feature(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_implementation_has_feature_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_implementation_has_feature::<E>) } }

pub struct NodeListClass<E>(PhantomData<E>);

impl<E: Engine> NodeListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "NodeList",
        id: ClassId(52),
        last: ClassId(52),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(node_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(node_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(node_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(node_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: true,
        map: None,
    };
}

fn node_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NodeListClass::<E>::DEF, "NodeList index getter")?;
        impls::node_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn node_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, node_list_index::<E>) } }

fn node_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &NodeListClass::<E>::DEF, impls::node_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn node_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, node_list_count::<E>) } }

fn node_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NodeListClass::<E>::DEF, "NodeList.length getter")?;
        impls::node_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, node_list_get_length::<E>) } }

fn node_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NodeListClass::<E>::DEF, "NodeList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::node_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn node_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, node_list_item::<E>) } }

pub struct HTMLCollectionClass<E>(PhantomData<E>);

impl<E: Engine> HTMLCollectionClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "HTMLCollection",
        id: ClassId(53),
        last: ClassId(53),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(html_collection_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(html_collection_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
            Operation { name: "namedItem", length: 1, call: unsafe { Bound::host_fn(html_collection_named_item_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(html_collection_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(html_collection_count_abi::<E>) }),
        named: Some(unsafe { Bound::named(html_collection_named_abi::<E>) }),
        names: Some(unsafe { Bound::names(html_collection_names_abi::<E>) }),
        iterable: false,
        map: None,
    };
}

fn html_collection_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection index getter")?;
        impls::html_collection::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn html_collection_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, html_collection_index::<E>) } }

fn html_collection_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &HTMLCollectionClass::<E>::DEF, impls::html_collection::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn html_collection_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, html_collection_count::<E>) } }

fn html_collection_named<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection named getter")?;
        let name = e.as_string(name).expect("a property name");
        impls::html_collection::named_item(e, h, this, name).map(lists::OrAbsent)
    })
}

// SAFETY: called as the named getter of its table
unsafe extern "C" fn html_collection_named_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, html_collection_named::<E>) } }

fn html_collection_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection named property names")?;
        impls::html_collection::supported_names(e, h, this)
    })
}

// SAFETY: called as the names of its table
unsafe extern "C" fn html_collection_names_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u64 { unsafe { shell::get(ctx, this, html_collection_names::<E>) } }

fn html_collection_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection.length getter")?;
        impls::html_collection::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_collection_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, html_collection_get_length::<E>) } }

fn html_collection_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::html_collection::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_collection_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, html_collection_item::<E>) } }

fn html_collection_named_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HTMLCollectionClass::<E>::DEF, "HTMLCollection.namedItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::html_collection::named_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn html_collection_named_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, html_collection_named_item::<E>) } }

pub struct DOMTokenListClass<E>(PhantomData<E>);

impl<E: Engine> DOMTokenListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMTokenList",
        id: ClassId(54),
        last: ClassId(54),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(dom_token_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "value", get: unsafe { Bound::host_fn(dom_token_list_get_value_abi::<E>) }, set: Some(unsafe { Bound::host_fn(dom_token_list_set_value_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(dom_token_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableString, effects: Effects::THROWS } },
            Operation { name: "contains", length: 1, call: unsafe { Bound::host_fn(dom_token_list_contains_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "add", length: 0, call: unsafe { Bound::host_fn(dom_token_list_add_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "remove", length: 0, call: unsafe { Bound::host_fn(dom_token_list_remove_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "toggle", length: 1, call: unsafe { Bound::host_fn(dom_token_list_toggle_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "replace", length: 2, call: unsafe { Bound::host_fn(dom_token_list_replace_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "supports", length: 1, call: unsafe { Bound::host_fn(dom_token_list_supports_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "toString", length: 0, call: unsafe { Bound::host_fn(dom_token_list_to_string_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(dom_token_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(dom_token_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: true,
        map: None,
    };
}

fn dom_token_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList index getter")?;
        impls::dom_token_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn dom_token_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, dom_token_list_index::<E>) } }

fn dom_token_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &DOMTokenListClass::<E>::DEF, impls::dom_token_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn dom_token_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, dom_token_list_count::<E>) } }

fn dom_token_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.length getter")?;
        impls::dom_token_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_token_list_get_length::<E>) } }

fn dom_token_list_get_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.value getter")?;
        impls::dom_token_list::value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_get_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_token_list_get_value::<E>) } }

fn dom_token_list_set_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.value setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::dom_token_list::set_value(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_set_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, dom_token_list_set_value::<E>) } }

fn dom_token_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::dom_token_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_item::<E>) } }

fn dom_token_list_contains<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.contains")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::dom_token_list::contains(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_contains_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_contains::<E>) } }

fn dom_token_list_add<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.add")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(cv::dom_string(e, h, v)?); }
        impls::dom_token_list::add(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_add_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_add::<E>) } }

fn dom_token_list_remove<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.remove")?;
        let mut a0 = Vec::with_capacity(args.len().saturating_sub(0));
        for &v in args.get(0..).unwrap_or(&[]) { a0.push(cv::dom_string(e, h, v)?); }
        impls::dom_token_list::remove(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_remove_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_remove::<E>) } }

fn dom_token_list_toggle<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.toggle")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::dom_token_list::toggle(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_toggle_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_toggle::<E>) } }

fn dom_token_list_replace<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.replace")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::dom_token_list::replace(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_replace_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_replace::<E>) } }

fn dom_token_list_supports<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.supports")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::dom_token_list::supports(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_supports_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_supports::<E>) } }

fn dom_token_list_to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMTokenListClass::<E>::DEF, "DOMTokenList.toString")?;
        impls::dom_token_list::to_string(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_token_list_to_string_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_token_list_to_string::<E>) } }

pub struct TextDecoderClass<E>(PhantomData<E>);

impl<E: Engine> TextDecoderClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "TextDecoder",
        id: ClassId(55),
        last: ClassId(55),
        parent: None,
        attributes: &[
            Attribute { name: "encoding", get: unsafe { Bound::host_fn(text_decoder_get_encoding_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "fatal", get: unsafe { Bound::host_fn(text_decoder_get_fatal_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ignoreBOM", get: unsafe { Bound::host_fn(text_decoder_get_ignore_bom_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "decode", length: 0, call: unsafe { Bound::host_fn(text_decoder_decode_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::String, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(text_decoder_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn text_decoder_get_encoding<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextDecoderClass::<E>::DEF, "TextDecoder.encoding getter")?;
        impls::text_decoder::encoding(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_decoder_get_encoding_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, text_decoder_get_encoding::<E>) } }

fn text_decoder_get_fatal<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextDecoderClass::<E>::DEF, "TextDecoder.fatal getter")?;
        impls::text_decoder::fatal(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_decoder_get_fatal_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, text_decoder_get_fatal::<E>) } }

fn text_decoder_get_ignore_bom<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextDecoderClass::<E>::DEF, "TextDecoder.ignoreBOM getter")?;
        impls::text_decoder::ignore_bom(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_decoder_get_ignore_bom_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, text_decoder_get_ignore_bom::<E>) } }

fn text_decoder_decode<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextDecoderClass::<E>::DEF, "TextDecoder.decode")?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::text_decoder::decode(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_decoder_decode_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_decoder_decode::<E>) } }

fn text_decoder_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::dom_string_or(e, h, cv::arg::<E>(args, 0), b"utf-8")?;
        let a1 = cv::arg::<E>(args, 1);
        impls::text_decoder::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_decoder_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_decoder_constructor::<E>) } }

pub struct TextEncoderClass<E>(PhantomData<E>);

impl<E: Engine> TextEncoderClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "TextEncoder",
        id: ClassId(56),
        last: ClassId(56),
        parent: None,
        attributes: &[
            Attribute { name: "encoding", get: unsafe { Bound::host_fn(text_encoder_get_encoding_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "encode", length: 0, call: unsafe { Bound::host_fn(text_encoder_encode_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
            Operation { name: "encodeInto", length: 2, call: unsafe { Bound::host_fn(text_encoder_encode_into_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(text_encoder_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn text_encoder_get_encoding<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextEncoderClass::<E>::DEF, "TextEncoder.encoding getter")?;
        impls::text_encoder::encoding(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_encoder_get_encoding_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, text_encoder_get_encoding::<E>) } }

fn text_encoder_encode<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextEncoderClass::<E>::DEF, "TextEncoder.encode")?;
        let a0 = cv::usv_string_or(e, h, cv::arg::<E>(args, 0), b"")?;
        impls::text_encoder::encode(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_encoder_encode_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_encoder_encode::<E>) } }

fn text_encoder_encode_into<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &TextEncoderClass::<E>::DEF, "TextEncoder.encodeInto")?;
        cv::need(e, args, 2)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::text_encoder::encode_into(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_encoder_encode_into_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_encoder_encode_into::<E>) } }

fn text_encoder_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::text_encoder::constructor(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn text_encoder_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, text_encoder_constructor::<E>) } }

pub struct HeadersClass<E>(PhantomData<E>);

impl<E: Engine> HeadersClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Headers",
        id: ClassId(57),
        last: ClassId(57),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "append", length: 2, call: unsafe { Bound::host_fn(headers_append_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "delete", length: 1, call: unsafe { Bound::host_fn(headers_delete_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "get", length: 1, call: unsafe { Bound::host_fn(headers_get_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getSetCookie", length: 0, call: unsafe { Bound::host_fn(headers_get_set_cookie_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "has", length: 1, call: unsafe { Bound::host_fn(headers_has_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "set", length: 2, call: unsafe { Bound::host_fn(headers_set_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "entries", length: 0, call: unsafe { Bound::host_fn(headers_entries_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "keys", length: 0, call: unsafe { Bound::host_fn(headers_keys_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "values", length: 0, call: unsafe { Bound::host_fn(headers_values_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "forEach", length: 1, call: unsafe { Bound::host_fn(headers_for_each_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::Undefined, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(headers_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn headers_append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.append")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::headers::append(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_append_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_append::<E>) } }

fn headers_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.delete")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::headers::delete(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_delete_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_delete::<E>) } }

fn headers_get<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.get")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::headers::get(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_get_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_get::<E>) } }

fn headers_get_set_cookie<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.getSetCookie")?;
        impls::headers::get_set_cookie(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_get_set_cookie_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_get_set_cookie::<E>) } }

fn headers_has<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.has")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::headers::has(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_has_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_has::<E>) } }

fn headers_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.set")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::headers::set(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_set::<E>) } }

fn headers_entries<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.entries")?;
        impls::headers::entries(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_entries_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_entries::<E>) } }

fn headers_keys<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.keys")?;
        impls::headers::keys(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_keys_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_keys::<E>) } }

fn headers_values<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.values")?;
        impls::headers::values(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_values_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_values::<E>) } }

fn headers_for_each<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HeadersClass::<E>::DEF, "Headers.forEach")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::headers::for_each(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_for_each_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_for_each::<E>) } }

fn headers_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        impls::headers::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn headers_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, headers_constructor::<E>) } }

pub struct RequestClass<E>(PhantomData<E>);

impl<E: Engine> RequestClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Request",
        id: ClassId(58),
        last: ClassId(58),
        parent: None,
        attributes: &[
            Attribute { name: "method", get: unsafe { Bound::host_fn(request_get_method_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "url", get: unsafe { Bound::host_fn(request_get_url_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "headers", get: unsafe { Bound::host_fn(request_get_headers_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "destination", get: unsafe { Bound::host_fn(request_get_destination_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "mode", get: unsafe { Bound::host_fn(request_get_mode_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "credentials", get: unsafe { Bound::host_fn(request_get_credentials_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cache", get: unsafe { Bound::host_fn(request_get_cache_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "redirect", get: unsafe { Bound::host_fn(request_get_redirect_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "signal", get: unsafe { Bound::host_fn(request_get_signal_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "body", get: unsafe { Bound::host_fn(request_get_body_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "bodyUsed", get: unsafe { Bound::host_fn(request_get_body_used_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "clone", length: 0, call: unsafe { Bound::host_fn(request_clone_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "arrayBuffer", length: 0, call: unsafe { Bound::host_fn(request_array_buffer_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "blob", length: 0, call: unsafe { Bound::host_fn(request_blob_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "bytes", length: 0, call: unsafe { Bound::host_fn(request_bytes_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "json", length: 0, call: unsafe { Bound::host_fn(request_json_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "text", length: 0, call: unsafe { Bound::host_fn(request_text_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(request_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn request_get_method<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.method getter")?;
        impls::request::method(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_method_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_method::<E>) } }

fn request_get_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.url getter")?;
        impls::request::url(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_url::<E>) } }

fn request_get_headers<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.headers getter")?;
        impls::request::headers(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_headers_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_headers::<E>) } }

fn request_get_destination<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.destination getter")?;
        impls::request::destination(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_destination_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_destination::<E>) } }

fn request_get_mode<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.mode getter")?;
        impls::request::mode(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_mode_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_mode::<E>) } }

fn request_get_credentials<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.credentials getter")?;
        impls::request::credentials(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_credentials_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_credentials::<E>) } }

fn request_get_cache<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.cache getter")?;
        impls::request::cache(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_cache_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_cache::<E>) } }

fn request_get_redirect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.redirect getter")?;
        impls::request::redirect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_redirect_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_redirect::<E>) } }

fn request_get_signal<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.signal getter")?;
        impls::request::signal(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_signal_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_signal::<E>) } }

fn request_get_body<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.body getter")?;
        impls::request::body(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_body_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_body::<E>) } }

fn request_get_body_used<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.bodyUsed getter")?;
        impls::request::body_used(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_get_body_used_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, request_get_body_used::<E>) } }

fn request_clone<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.clone")?;
        impls::request::clone(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_clone_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_clone::<E>) } }

fn request_array_buffer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.arrayBuffer")?;
        impls::request::array_buffer(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_array_buffer_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_array_buffer::<E>) } }

fn request_blob<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.blob")?;
        impls::request::blob(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_blob_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_blob::<E>) } }

fn request_bytes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.bytes")?;
        impls::request::bytes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_bytes_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_bytes::<E>) } }

fn request_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.json")?;
        impls::request::json(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_json_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_json::<E>) } }

fn request_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &RequestClass::<E>::DEF, "Request.text")?;
        impls::request::text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_text::<E>) } }

fn request_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::request::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn request_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, request_constructor::<E>) } }

pub struct ResponseClass<E>(PhantomData<E>);

impl<E: Engine> ResponseClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Response",
        id: ClassId(59),
        last: ClassId(59),
        parent: None,
        attributes: &[
            Attribute { name: "type", get: unsafe { Bound::host_fn(response_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "url", get: unsafe { Bound::host_fn(response_get_url_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "redirected", get: unsafe { Bound::host_fn(response_get_redirected_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "status", get: unsafe { Bound::host_fn(response_get_status_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ok", get: unsafe { Bound::host_fn(response_get_ok_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "statusText", get: unsafe { Bound::host_fn(response_get_status_text_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "headers", get: unsafe { Bound::host_fn(response_get_headers_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "body", get: unsafe { Bound::host_fn(response_get_body_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "bodyUsed", get: unsafe { Bound::host_fn(response_get_body_used_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "clone", length: 0, call: unsafe { Bound::host_fn(response_clone_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "arrayBuffer", length: 0, call: unsafe { Bound::host_fn(response_array_buffer_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "blob", length: 0, call: unsafe { Bound::host_fn(response_blob_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "bytes", length: 0, call: unsafe { Bound::host_fn(response_bytes_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "json", length: 0, call: unsafe { Bound::host_fn(response_json_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "text", length: 0, call: unsafe { Bound::host_fn(response_text_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[
            Operation { name: "error", length: 0, call: unsafe { Bound::host_fn(response_error_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "redirect", length: 1, call: unsafe { Bound::host_fn(response_redirect_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT) } },
        ],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(response_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn response_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.type getter")?;
        impls::response::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_type::<E>) } }

fn response_get_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.url getter")?;
        impls::response::url(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_url::<E>) } }

fn response_get_redirected<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.redirected getter")?;
        impls::response::redirected(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_redirected_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_redirected::<E>) } }

fn response_get_status<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.status getter")?;
        impls::response::status(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_status_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_status::<E>) } }

fn response_get_ok<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.ok getter")?;
        impls::response::ok(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_ok_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_ok::<E>) } }

fn response_get_status_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.statusText getter")?;
        impls::response::status_text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_status_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_status_text::<E>) } }

fn response_get_headers<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.headers getter")?;
        impls::response::headers(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_headers_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_headers::<E>) } }

fn response_get_body<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.body getter")?;
        impls::response::body(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_body_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_body::<E>) } }

fn response_get_body_used<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.bodyUsed getter")?;
        impls::response::body_used(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_get_body_used_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, response_get_body_used::<E>) } }

fn response_clone<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.clone")?;
        impls::response::clone(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_clone_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_clone::<E>) } }

fn response_array_buffer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.arrayBuffer")?;
        impls::response::array_buffer(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_array_buffer_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_array_buffer::<E>) } }

fn response_blob<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.blob")?;
        impls::response::blob(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_blob_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_blob::<E>) } }

fn response_bytes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.bytes")?;
        impls::response::bytes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_bytes_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_bytes::<E>) } }

fn response_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.json")?;
        impls::response::json(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_json_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_json::<E>) } }

fn response_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResponseClass::<E>::DEF, "Response.text")?;
        impls::response::text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_text::<E>) } }

fn response_error<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        impls::response::error(e, h)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_error_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_error::<E>) } }

fn response_redirect<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::response::redirect(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_redirect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_redirect::<E>) } }

fn response_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::any_or_null::<E>(e, cv::arg::<E>(args, 0));
        let a1 = cv::arg::<E>(args, 1);
        impls::response::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn response_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, response_constructor::<E>) } }

pub struct BlobClass<E>(PhantomData<E>);

impl<E: Engine> BlobClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Blob",
        id: ClassId(60),
        last: ClassId(60),
        parent: None,
        attributes: &[
            Attribute { name: "size", get: unsafe { Bound::host_fn(blob_get_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "type", get: unsafe { Bound::host_fn(blob_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "slice", length: 0, call: unsafe { Bound::host_fn(blob_slice_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any, IdlType::Any], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "text", length: 0, call: unsafe { Bound::host_fn(blob_text_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "arrayBuffer", length: 0, call: unsafe { Bound::host_fn(blob_array_buffer_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(blob_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn blob_get_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &BlobClass::<E>::DEF, "Blob.size getter")?;
        impls::blob::size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_get_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, blob_get_size::<E>) } }

fn blob_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &BlobClass::<E>::DEF, "Blob.type getter")?;
        impls::blob::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, blob_get_type::<E>) } }

fn blob_slice<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &BlobClass::<E>::DEF, "Blob.slice")?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        let a2 = cv::arg::<E>(args, 2);
        impls::blob::slice(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_slice_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, blob_slice::<E>) } }

fn blob_text<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &BlobClass::<E>::DEF, "Blob.text")?;
        impls::blob::text(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_text_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, blob_text::<E>) } }

fn blob_array_buffer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &BlobClass::<E>::DEF, "Blob.arrayBuffer")?;
        impls::blob::array_buffer(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_array_buffer_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, blob_array_buffer::<E>) } }

fn blob_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::blob::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn blob_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, blob_constructor::<E>) } }

pub struct DOMRectReadOnlyClass<E>(PhantomData<E>);

impl<E: Engine> DOMRectReadOnlyClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMRectReadOnly",
        id: ClassId(61),
        last: ClassId(62),
        parent: None,
        attributes: &[
            Attribute { name: "x", get: unsafe { Bound::host_fn(dom_rect_read_only_get_x_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "y", get: unsafe { Bound::host_fn(dom_rect_read_only_get_y_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "width", get: unsafe { Bound::host_fn(dom_rect_read_only_get_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "height", get: unsafe { Bound::host_fn(dom_rect_read_only_get_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "top", get: unsafe { Bound::host_fn(dom_rect_read_only_get_top_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "right", get: unsafe { Bound::host_fn(dom_rect_read_only_get_right_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "bottom", get: unsafe { Bound::host_fn(dom_rect_read_only_get_bottom_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "left", get: unsafe { Bound::host_fn(dom_rect_read_only_get_left_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "toJSON", length: 0, call: unsafe { Bound::host_fn(dom_rect_read_only_to_json_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(dom_rect_read_only_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn dom_rect_read_only_get_x<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.x getter")?;
        impls::dom_rect_read_only::x(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_x_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_x::<E>) } }

fn dom_rect_read_only_get_y<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.y getter")?;
        impls::dom_rect_read_only::y(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_y_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_y::<E>) } }

fn dom_rect_read_only_get_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.width getter")?;
        impls::dom_rect_read_only::width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_width::<E>) } }

fn dom_rect_read_only_get_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.height getter")?;
        impls::dom_rect_read_only::height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_height::<E>) } }

fn dom_rect_read_only_get_top<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.top getter")?;
        impls::dom_rect_read_only::top(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_top_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_top::<E>) } }

fn dom_rect_read_only_get_right<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.right getter")?;
        impls::dom_rect_read_only::right(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_right_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_right::<E>) } }

fn dom_rect_read_only_get_bottom<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.bottom getter")?;
        impls::dom_rect_read_only::bottom(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_bottom_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_bottom::<E>) } }

fn dom_rect_read_only_get_left<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.left getter")?;
        impls::dom_rect_read_only::left(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_get_left_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_read_only_get_left::<E>) } }

fn dom_rect_read_only_to_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectReadOnlyClass::<E>::DEF, "DOMRectReadOnly.toJSON")?;
        impls::dom_rect_read_only::to_json(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_to_json_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_rect_read_only_to_json::<E>) } }

fn dom_rect_read_only_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        let a2 = cv::arg::<E>(args, 2);
        let a3 = cv::arg::<E>(args, 3);
        impls::dom_rect_read_only::constructor(e, h, a0, a1, a2, a3)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_read_only_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_rect_read_only_constructor::<E>) } }

pub struct DOMRectClass<E>(PhantomData<E>);

impl<E: Engine> DOMRectClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMRect",
        id: ClassId(62),
        last: ClassId(62),
        parent: Some(&DOMRectReadOnlyClass::<E>::DEF),
        attributes: &[
            Attribute { name: "x", get: unsafe { Bound::host_fn(dom_rect_get_x_abi::<E>) }, set: Some(unsafe { Bound::host_fn(dom_rect_set_x_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "y", get: unsafe { Bound::host_fn(dom_rect_get_y_abi::<E>) }, set: Some(unsafe { Bound::host_fn(dom_rect_set_y_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "width", get: unsafe { Bound::host_fn(dom_rect_get_width_abi::<E>) }, set: Some(unsafe { Bound::host_fn(dom_rect_set_width_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
            Attribute { name: "height", get: unsafe { Bound::host_fn(dom_rect_get_height_abi::<E>) }, set: Some(unsafe { Bound::host_fn(dom_rect_set_height_abi::<E>) }), sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::THROWS.with(Effects::WRITES) } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(dom_rect_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn dom_rect_get_x<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.x getter")?;
        impls::dom_rect::x(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_get_x_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_get_x::<E>) } }

fn dom_rect_set_x<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.x setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::dom_rect::set_x(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_set_x_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, dom_rect_set_x::<E>) } }

fn dom_rect_get_y<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.y getter")?;
        impls::dom_rect::y(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_get_y_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_get_y::<E>) } }

fn dom_rect_set_y<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.y setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::dom_rect::set_y(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_set_y_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, dom_rect_set_y::<E>) } }

fn dom_rect_get_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.width getter")?;
        impls::dom_rect::width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_get_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_get_width::<E>) } }

fn dom_rect_set_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.width setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::dom_rect::set_width(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_set_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, dom_rect_set_width::<E>) } }

fn dom_rect_get_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.height getter")?;
        impls::dom_rect::height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_get_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_get_height::<E>) } }

fn dom_rect_set_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectClass::<E>::DEF, "DOMRect.height setter")?;
        let value = cv::to_double(e, h, value)?;
        impls::dom_rect::set_height(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_set_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, dom_rect_set_height::<E>) } }

fn dom_rect_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        let a2 = cv::arg::<E>(args, 2);
        let a3 = cv::arg::<E>(args, 3);
        impls::dom_rect::constructor(e, h, a0, a1, a2, a3)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_rect_constructor::<E>) } }

pub struct DOMRectListClass<E>(PhantomData<E>);

impl<E: Engine> DOMRectListClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMRectList",
        id: ClassId(63),
        last: ClassId(63),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(dom_rect_list_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "item", length: 1, call: unsafe { Bound::host_fn(dom_rect_list_item_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableObject, effects: Effects::THROWS } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: Some(unsafe { Bound::index(dom_rect_list_index_abi::<E>) }),
        length: Some(unsafe { Bound::length(dom_rect_list_count_abi::<E>) }),
        named: None,
        names: None,
        iterable: false,
        map: None,
    };
}

fn dom_rect_list_index<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, index: u32) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectListClass::<E>::DEF, "DOMRectList index getter")?;
        impls::dom_rect_list::item(e, h, this, index).map(lists::OrAbsent)
    })
}

// SAFETY: called as the index getter of its table
unsafe extern "C" fn dom_rect_list_index_abi<E: Engine>(ctx: *mut Ctx, this: u64, index: u32) -> u64 { unsafe { shell::index(ctx, this, index, dom_rect_list_index::<E>) } }

fn dom_rect_list_count<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> u32 {
    lists::count(e, h, this, &DOMRectListClass::<E>::DEF, impls::dom_rect_list::length)
}

// SAFETY: called as the length of its table
unsafe extern "C" fn dom_rect_list_count_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u32 { unsafe { shell::count(ctx, this, dom_rect_list_count::<E>) } }

fn dom_rect_list_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectListClass::<E>::DEF, "DOMRectList.length getter")?;
        impls::dom_rect_list::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_list_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, dom_rect_list_get_length::<E>) } }

fn dom_rect_list_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMRectListClass::<E>::DEF, "DOMRectList.item")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::dom_rect_list::item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn dom_rect_list_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, dom_rect_list_item::<E>) } }

pub struct DOMStringMapClass<E>(PhantomData<E>);

impl<E: Engine> DOMStringMapClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "DOMStringMap",
        id: ClassId(64),
        last: ClassId(64),
        parent: None,
        attributes: &[],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: None,
        length: None,
        named: Some(unsafe { Bound::named(dom_string_map_named_abi::<E>) }),
        names: None,
        iterable: false,
        map: Some(NamedMap {
            set: unsafe { Bound::named_set(dom_string_map_named_set_abi::<E>) },
            delete: unsafe { Bound::named_delete(dom_string_map_named_delete_abi::<E>) },
            names: unsafe { Bound::names(dom_string_map_names_abi::<E>) },
            override_builtins: true,
        }),
    };
}

fn dom_string_map_named<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMStringMapClass::<E>::DEF, "DOMStringMap named getter")?;
        let name = e.as_string(name).expect("a property name");
        impls::dom_string_map::named_get(e, h, this, name).map(lists::OrAbsent)
    })
}

// SAFETY: called as the named getter of its table
unsafe extern "C" fn dom_string_map_named_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, dom_string_map_named::<E>) } }

fn dom_string_map_named_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMStringMapClass::<E>::DEF, "DOMStringMap named setter")?;
        let name = e.as_string(name).expect("a property name");
        let value = cv::dom_string(e, h, value)?;
        impls::dom_string_map::named_set(e, h, this, name, value)
    })
}

// SAFETY: called as the named setter of its table
unsafe extern "C" fn dom_string_map_named_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64, value: u64) -> u64 { unsafe { shell::named_set(ctx, this, name, value, dom_string_map_named_set::<E>) } }

fn dom_string_map_named_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMStringMapClass::<E>::DEF, "DOMStringMap named deleter")?;
        let name = e.as_string(name).expect("a property name");
        impls::dom_string_map::named_delete(e, h, this, name)
    })
}

// SAFETY: called as the named deleter of its table
unsafe extern "C" fn dom_string_map_named_delete_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, dom_string_map_named_delete::<E>) } }

fn dom_string_map_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &DOMStringMapClass::<E>::DEF, "DOMStringMap named property names")?;
        impls::dom_string_map::supported_names(e, h, this)
    })
}

// SAFETY: called as the names of its table
unsafe extern "C" fn dom_string_map_names_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u64 { unsafe { shell::get(ctx, this, dom_string_map_names::<E>) } }

pub struct MutationObserverClass<E>(PhantomData<E>);

impl<E: Engine> MutationObserverClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MutationObserver",
        id: ClassId(65),
        last: ClassId(65),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "observe", length: 1, call: unsafe { Bound::host_fn(mutation_observer_observe_abi::<E>) }, sig: Signature { args: &[IdlType::Object, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "disconnect", length: 0, call: unsafe { Bound::host_fn(mutation_observer_disconnect_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "takeRecords", length: 0, call: unsafe { Bound::host_fn(mutation_observer_take_records_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(mutation_observer_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn mutation_observer_observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationObserverClass::<E>::DEF, "MutationObserver.observe")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &NodeClass::<E>::DEF)?;
        let a1 = cv::arg::<E>(args, 1);
        impls::mutation_observer::observe(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_observer_observe_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, mutation_observer_observe::<E>) } }

fn mutation_observer_disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationObserverClass::<E>::DEF, "MutationObserver.disconnect")?;
        impls::mutation_observer::disconnect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_observer_disconnect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, mutation_observer_disconnect::<E>) } }

fn mutation_observer_take_records<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationObserverClass::<E>::DEF, "MutationObserver.takeRecords")?;
        impls::mutation_observer::take_records(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_observer_take_records_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, mutation_observer_take_records::<E>) } }

fn mutation_observer_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::mutation_observer::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_observer_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, mutation_observer_constructor::<E>) } }

pub struct MutationRecordClass<E>(PhantomData<E>);

impl<E: Engine> MutationRecordClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "MutationRecord",
        id: ClassId(66),
        last: ClassId(66),
        parent: None,
        attributes: &[
            Attribute { name: "type", get: unsafe { Bound::host_fn(mutation_record_get_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "target", get: unsafe { Bound::host_fn(mutation_record_get_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "addedNodes", get: unsafe { Bound::host_fn(mutation_record_get_added_nodes_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "removedNodes", get: unsafe { Bound::host_fn(mutation_record_get_removed_nodes_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "previousSibling", get: unsafe { Bound::host_fn(mutation_record_get_previous_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "nextSibling", get: unsafe { Bound::host_fn(mutation_record_get_next_sibling_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "attributeName", get: unsafe { Bound::host_fn(mutation_record_get_attribute_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "attributeNamespace", get: unsafe { Bound::host_fn(mutation_record_get_attribute_namespace_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "oldValue", get: unsafe { Bound::host_fn(mutation_record_get_old_value_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableString, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn mutation_record_get_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.type getter")?;
        impls::mutation_record::r#type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_type::<E>) } }

fn mutation_record_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.target getter")?;
        impls::mutation_record::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_target::<E>) } }

fn mutation_record_get_added_nodes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.addedNodes getter")?;
        impls::mutation_record::added_nodes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_added_nodes_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_added_nodes::<E>) } }

fn mutation_record_get_removed_nodes<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.removedNodes getter")?;
        impls::mutation_record::removed_nodes(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_removed_nodes_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_removed_nodes::<E>) } }

fn mutation_record_get_previous_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.previousSibling getter")?;
        impls::mutation_record::previous_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_previous_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_previous_sibling::<E>) } }

fn mutation_record_get_next_sibling<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.nextSibling getter")?;
        impls::mutation_record::next_sibling(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_next_sibling_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_next_sibling::<E>) } }

fn mutation_record_get_attribute_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.attributeName getter")?;
        impls::mutation_record::attribute_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_attribute_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_attribute_name::<E>) } }

fn mutation_record_get_attribute_namespace<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.attributeNamespace getter")?;
        impls::mutation_record::attribute_namespace(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_attribute_namespace_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_attribute_namespace::<E>) } }

fn mutation_record_get_old_value<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &MutationRecordClass::<E>::DEF, "MutationRecord.oldValue getter")?;
        impls::mutation_record::old_value(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn mutation_record_get_old_value_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, mutation_record_get_old_value::<E>) } }

pub struct IntersectionObserverClass<E>(PhantomData<E>);

impl<E: Engine> IntersectionObserverClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "IntersectionObserver",
        id: ClassId(67),
        last: ClassId(67),
        parent: None,
        attributes: &[
            Attribute { name: "root", get: unsafe { Bound::host_fn(intersection_observer_get_root_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "rootMargin", get: unsafe { Bound::host_fn(intersection_observer_get_root_margin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "scrollMargin", get: unsafe { Bound::host_fn(intersection_observer_get_scroll_margin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "thresholds", get: unsafe { Bound::host_fn(intersection_observer_get_thresholds_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "delay", get: unsafe { Bound::host_fn(intersection_observer_get_delay_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "trackVisibility", get: unsafe { Bound::host_fn(intersection_observer_get_track_visibility_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "observe", length: 1, call: unsafe { Bound::host_fn(intersection_observer_observe_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "unobserve", length: 1, call: unsafe { Bound::host_fn(intersection_observer_unobserve_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "disconnect", length: 0, call: unsafe { Bound::host_fn(intersection_observer_disconnect_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "takeRecords", length: 0, call: unsafe { Bound::host_fn(intersection_observer_take_records_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(intersection_observer_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn intersection_observer_get_root<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.root getter")?;
        impls::intersection_observer::root(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_root_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_root::<E>) } }

fn intersection_observer_get_root_margin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.rootMargin getter")?;
        impls::intersection_observer::root_margin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_root_margin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_root_margin::<E>) } }

fn intersection_observer_get_scroll_margin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.scrollMargin getter")?;
        impls::intersection_observer::scroll_margin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_scroll_margin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_scroll_margin::<E>) } }

fn intersection_observer_get_thresholds<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.thresholds getter")?;
        impls::intersection_observer::thresholds(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_thresholds_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_thresholds::<E>) } }

fn intersection_observer_get_delay<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.delay getter")?;
        impls::intersection_observer::delay(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_delay_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_delay::<E>) } }

fn intersection_observer_get_track_visibility<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.trackVisibility getter")?;
        impls::intersection_observer::track_visibility(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_get_track_visibility_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_get_track_visibility::<E>) } }

fn intersection_observer_observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.observe")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &ElementClass::<E>::DEF)?;
        impls::intersection_observer::observe(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_observe_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, intersection_observer_observe::<E>) } }

fn intersection_observer_unobserve<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.unobserve")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &ElementClass::<E>::DEF)?;
        impls::intersection_observer::unobserve(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_unobserve_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, intersection_observer_unobserve::<E>) } }

fn intersection_observer_disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.disconnect")?;
        impls::intersection_observer::disconnect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_disconnect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, intersection_observer_disconnect::<E>) } }

fn intersection_observer_take_records<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverClass::<E>::DEF, "IntersectionObserver.takeRecords")?;
        impls::intersection_observer::take_records(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_take_records_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, intersection_observer_take_records::<E>) } }

fn intersection_observer_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::intersection_observer::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, intersection_observer_constructor::<E>) } }

pub struct IntersectionObserverEntryClass<E>(PhantomData<E>);

impl<E: Engine> IntersectionObserverEntryClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "IntersectionObserverEntry",
        id: ClassId(68),
        last: ClassId(68),
        parent: None,
        attributes: &[
            Attribute { name: "time", get: unsafe { Bound::host_fn(intersection_observer_entry_get_time_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "rootBounds", get: unsafe { Bound::host_fn(intersection_observer_entry_get_root_bounds_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::NullableObject, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "boundingClientRect", get: unsafe { Bound::host_fn(intersection_observer_entry_get_bounding_client_rect_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "intersectionRect", get: unsafe { Bound::host_fn(intersection_observer_entry_get_intersection_rect_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "isIntersecting", get: unsafe { Bound::host_fn(intersection_observer_entry_get_is_intersecting_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "isVisible", get: unsafe { Bound::host_fn(intersection_observer_entry_get_is_visible_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "intersectionRatio", get: unsafe { Bound::host_fn(intersection_observer_entry_get_intersection_ratio_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "target", get: unsafe { Bound::host_fn(intersection_observer_entry_get_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn intersection_observer_entry_get_time<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.time getter")?;
        impls::intersection_observer_entry::time(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_time_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_time::<E>) } }

fn intersection_observer_entry_get_root_bounds<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.rootBounds getter")?;
        impls::intersection_observer_entry::root_bounds(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_root_bounds_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_root_bounds::<E>) } }

fn intersection_observer_entry_get_bounding_client_rect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.boundingClientRect getter")?;
        impls::intersection_observer_entry::bounding_client_rect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_bounding_client_rect_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_bounding_client_rect::<E>) } }

fn intersection_observer_entry_get_intersection_rect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.intersectionRect getter")?;
        impls::intersection_observer_entry::intersection_rect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_intersection_rect_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_intersection_rect::<E>) } }

fn intersection_observer_entry_get_is_intersecting<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.isIntersecting getter")?;
        impls::intersection_observer_entry::is_intersecting(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_is_intersecting_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_is_intersecting::<E>) } }

fn intersection_observer_entry_get_is_visible<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.isVisible getter")?;
        impls::intersection_observer_entry::is_visible(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_is_visible_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_is_visible::<E>) } }

fn intersection_observer_entry_get_intersection_ratio<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.intersectionRatio getter")?;
        impls::intersection_observer_entry::intersection_ratio(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_intersection_ratio_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_intersection_ratio::<E>) } }

fn intersection_observer_entry_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &IntersectionObserverEntryClass::<E>::DEF, "IntersectionObserverEntry.target getter")?;
        impls::intersection_observer_entry::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn intersection_observer_entry_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, intersection_observer_entry_get_target::<E>) } }

pub struct ResizeObserverClass<E>(PhantomData<E>);

impl<E: Engine> ResizeObserverClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ResizeObserver",
        id: ClassId(69),
        last: ClassId(69),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "observe", length: 1, call: unsafe { Bound::host_fn(resize_observer_observe_abi::<E>) }, sig: Signature { args: &[IdlType::Object, IdlType::Any], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "unobserve", length: 1, call: unsafe { Bound::host_fn(resize_observer_unobserve_abi::<E>) }, sig: Signature { args: &[IdlType::Object], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "disconnect", length: 0, call: unsafe { Bound::host_fn(resize_observer_disconnect_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(resize_observer_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn resize_observer_observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverClass::<E>::DEF, "ResizeObserver.observe")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &ElementClass::<E>::DEF)?;
        let a1 = cv::arg::<E>(args, 1);
        impls::resize_observer::observe(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_observe_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, resize_observer_observe::<E>) } }

fn resize_observer_unobserve<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverClass::<E>::DEF, "ResizeObserver.unobserve")?;
        cv::need(e, args, 1)?;
        let a0 = cv::node(e, h, cv::arg::<E>(args, 0), &ElementClass::<E>::DEF)?;
        impls::resize_observer::unobserve(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_unobserve_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, resize_observer_unobserve::<E>) } }

fn resize_observer_disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverClass::<E>::DEF, "ResizeObserver.disconnect")?;
        impls::resize_observer::disconnect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_disconnect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, resize_observer_disconnect::<E>) } }

fn resize_observer_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::resize_observer::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, resize_observer_constructor::<E>) } }

pub struct ResizeObserverEntryClass<E>(PhantomData<E>);

impl<E: Engine> ResizeObserverEntryClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ResizeObserverEntry",
        id: ClassId(70),
        last: ClassId(70),
        parent: None,
        attributes: &[
            Attribute { name: "target", get: unsafe { Bound::host_fn(resize_observer_entry_get_target_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "contentRect", get: unsafe { Bound::host_fn(resize_observer_entry_get_content_rect_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "borderBoxSize", get: unsafe { Bound::host_fn(resize_observer_entry_get_border_box_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "contentBoxSize", get: unsafe { Bound::host_fn(resize_observer_entry_get_content_box_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "devicePixelContentBoxSize", get: unsafe { Bound::host_fn(resize_observer_entry_get_device_pixel_content_box_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn resize_observer_entry_get_target<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverEntryClass::<E>::DEF, "ResizeObserverEntry.target getter")?;
        impls::resize_observer_entry::target(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_entry_get_target_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_entry_get_target::<E>) } }

fn resize_observer_entry_get_content_rect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverEntryClass::<E>::DEF, "ResizeObserverEntry.contentRect getter")?;
        impls::resize_observer_entry::content_rect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_entry_get_content_rect_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_entry_get_content_rect::<E>) } }

fn resize_observer_entry_get_border_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverEntryClass::<E>::DEF, "ResizeObserverEntry.borderBoxSize getter")?;
        impls::resize_observer_entry::border_box_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_entry_get_border_box_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_entry_get_border_box_size::<E>) } }

fn resize_observer_entry_get_content_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverEntryClass::<E>::DEF, "ResizeObserverEntry.contentBoxSize getter")?;
        impls::resize_observer_entry::content_box_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_entry_get_content_box_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_entry_get_content_box_size::<E>) } }

fn resize_observer_entry_get_device_pixel_content_box_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverEntryClass::<E>::DEF, "ResizeObserverEntry.devicePixelContentBoxSize getter")?;
        impls::resize_observer_entry::device_pixel_content_box_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_entry_get_device_pixel_content_box_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_entry_get_device_pixel_content_box_size::<E>) } }

pub struct ResizeObserverSizeClass<E>(PhantomData<E>);

impl<E: Engine> ResizeObserverSizeClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ResizeObserverSize",
        id: ClassId(71),
        last: ClassId(71),
        parent: None,
        attributes: &[
            Attribute { name: "inlineSize", get: unsafe { Bound::host_fn(resize_observer_size_get_inline_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "blockSize", get: unsafe { Bound::host_fn(resize_observer_size_get_block_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn resize_observer_size_get_inline_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverSizeClass::<E>::DEF, "ResizeObserverSize.inlineSize getter")?;
        impls::resize_observer_size::inline_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_size_get_inline_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_size_get_inline_size::<E>) } }

fn resize_observer_size_get_block_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ResizeObserverSizeClass::<E>::DEF, "ResizeObserverSize.blockSize getter")?;
        impls::resize_observer_size::block_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn resize_observer_size_get_block_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, resize_observer_size_get_block_size::<E>) } }

pub struct ReadableStreamClass<E>(PhantomData<E>);

impl<E: Engine> ReadableStreamClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ReadableStream",
        id: ClassId(72),
        last: ClassId(72),
        parent: None,
        attributes: &[
            Attribute { name: "locked", get: unsafe { Bound::host_fn(readable_stream_get_locked_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "cancel", length: 0, call: unsafe { Bound::host_fn(readable_stream_cancel_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "getReader", length: 0, call: unsafe { Bound::host_fn(readable_stream_get_reader_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
            Operation { name: "pipeThrough", length: 1, call: unsafe { Bound::host_fn(readable_stream_pipe_through_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "pipeTo", length: 1, call: unsafe { Bound::host_fn(readable_stream_pipe_to_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(readable_stream_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn readable_stream_get_locked<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamClass::<E>::DEF, "ReadableStream.locked getter")?;
        impls::readable_stream::locked(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_get_locked_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, readable_stream_get_locked::<E>) } }

fn readable_stream_cancel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamClass::<E>::DEF, "ReadableStream.cancel")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream::cancel(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_cancel_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_cancel::<E>) } }

fn readable_stream_get_reader<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamClass::<E>::DEF, "ReadableStream.getReader")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream::get_reader(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_get_reader_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_get_reader::<E>) } }

fn readable_stream_pipe_through<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamClass::<E>::DEF, "ReadableStream.pipeThrough")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::readable_stream::pipe_through(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_pipe_through_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_pipe_through::<E>) } }

fn readable_stream_pipe_to<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamClass::<E>::DEF, "ReadableStream.pipeTo")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::readable_stream::pipe_to(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_pipe_to_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_pipe_to::<E>) } }

fn readable_stream_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::readable_stream::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_constructor::<E>) } }

pub struct ReadableStreamDefaultReaderClass<E>(PhantomData<E>);

impl<E: Engine> ReadableStreamDefaultReaderClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ReadableStreamDefaultReader",
        id: ClassId(73),
        last: ClassId(73),
        parent: None,
        attributes: &[
            Attribute { name: "closed", get: unsafe { Bound::host_fn(readable_stream_default_reader_get_closed_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "read", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_reader_read_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "releaseLock", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_reader_release_lock_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
            Operation { name: "cancel", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_reader_cancel_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(readable_stream_default_reader_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn readable_stream_default_reader_get_closed<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultReaderClass::<E>::DEF, "ReadableStreamDefaultReader.closed getter")?;
        impls::readable_stream_default_reader::closed(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_reader_get_closed_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, readable_stream_default_reader_get_closed::<E>) } }

fn readable_stream_default_reader_read<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultReaderClass::<E>::DEF, "ReadableStreamDefaultReader.read")?;
        impls::readable_stream_default_reader::read(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_reader_read_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_reader_read::<E>) } }

fn readable_stream_default_reader_release_lock<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultReaderClass::<E>::DEF, "ReadableStreamDefaultReader.releaseLock")?;
        impls::readable_stream_default_reader::release_lock(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_reader_release_lock_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_reader_release_lock::<E>) } }

fn readable_stream_default_reader_cancel<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultReaderClass::<E>::DEF, "ReadableStreamDefaultReader.cancel")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream_default_reader::cancel(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_reader_cancel_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_reader_cancel::<E>) } }

fn readable_stream_default_reader_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream_default_reader::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_reader_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_reader_constructor::<E>) } }

pub struct ReadableStreamDefaultControllerClass<E>(PhantomData<E>);

impl<E: Engine> ReadableStreamDefaultControllerClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "ReadableStreamDefaultController",
        id: ClassId(74),
        last: ClassId(74),
        parent: None,
        attributes: &[
            Attribute { name: "desiredSize", get: unsafe { Bound::host_fn(readable_stream_default_controller_get_desired_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "close", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_controller_close_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
            Operation { name: "enqueue", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_controller_enqueue_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "error", length: 0, call: unsafe { Bound::host_fn(readable_stream_default_controller_error_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn readable_stream_default_controller_get_desired_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultControllerClass::<E>::DEF, "ReadableStreamDefaultController.desiredSize getter")?;
        impls::readable_stream_default_controller::desired_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_controller_get_desired_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, readable_stream_default_controller_get_desired_size::<E>) } }

fn readable_stream_default_controller_close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultControllerClass::<E>::DEF, "ReadableStreamDefaultController.close")?;
        impls::readable_stream_default_controller::close(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_controller_close_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_controller_close::<E>) } }

fn readable_stream_default_controller_enqueue<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultControllerClass::<E>::DEF, "ReadableStreamDefaultController.enqueue")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream_default_controller::enqueue(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_controller_enqueue_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_controller_enqueue::<E>) } }

fn readable_stream_default_controller_error<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ReadableStreamDefaultControllerClass::<E>::DEF, "ReadableStreamDefaultController.error")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::readable_stream_default_controller::error(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn readable_stream_default_controller_error_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, readable_stream_default_controller_error::<E>) } }

pub struct WritableStreamClass<E>(PhantomData<E>);

impl<E: Engine> WritableStreamClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "WritableStream",
        id: ClassId(75),
        last: ClassId(75),
        parent: None,
        attributes: &[
            Attribute { name: "locked", get: unsafe { Bound::host_fn(writable_stream_get_locked_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "abort", length: 0, call: unsafe { Bound::host_fn(writable_stream_abort_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "close", length: 0, call: unsafe { Bound::host_fn(writable_stream_close_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "getWriter", length: 0, call: unsafe { Bound::host_fn(writable_stream_get_writer_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Object, effects: Effects::THROWS.with(Effects::NEW_OBJECT) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(writable_stream_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn writable_stream_get_locked<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamClass::<E>::DEF, "WritableStream.locked getter")?;
        impls::writable_stream::locked(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_get_locked_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, writable_stream_get_locked::<E>) } }

fn writable_stream_abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamClass::<E>::DEF, "WritableStream.abort")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::writable_stream::abort(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_abort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_abort::<E>) } }

fn writable_stream_close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamClass::<E>::DEF, "WritableStream.close")?;
        impls::writable_stream::close(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_close_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_close::<E>) } }

fn writable_stream_get_writer<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamClass::<E>::DEF, "WritableStream.getWriter")?;
        impls::writable_stream::get_writer(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_get_writer_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_get_writer::<E>) } }

fn writable_stream_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::writable_stream::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_constructor::<E>) } }

pub struct WritableStreamDefaultWriterClass<E>(PhantomData<E>);

impl<E: Engine> WritableStreamDefaultWriterClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "WritableStreamDefaultWriter",
        id: ClassId(76),
        last: ClassId(76),
        parent: None,
        attributes: &[
            Attribute { name: "closed", get: unsafe { Bound::host_fn(writable_stream_default_writer_get_closed_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "desiredSize", get: unsafe { Bound::host_fn(writable_stream_default_writer_get_desired_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "ready", get: unsafe { Bound::host_fn(writable_stream_default_writer_get_ready_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "abort", length: 0, call: unsafe { Bound::host_fn(writable_stream_default_writer_abort_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "close", length: 0, call: unsafe { Bound::host_fn(writable_stream_default_writer_close_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
            Operation { name: "releaseLock", length: 0, call: unsafe { Bound::host_fn(writable_stream_default_writer_release_lock_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::WRITES) } },
            Operation { name: "write", length: 0, call: unsafe { Bound::host_fn(writable_stream_default_writer_write_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::NEW_OBJECT).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(writable_stream_default_writer_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn writable_stream_default_writer_get_closed<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.closed getter")?;
        impls::writable_stream_default_writer::closed(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_get_closed_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, writable_stream_default_writer_get_closed::<E>) } }

fn writable_stream_default_writer_get_desired_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.desiredSize getter")?;
        impls::writable_stream_default_writer::desired_size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_get_desired_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, writable_stream_default_writer_get_desired_size::<E>) } }

fn writable_stream_default_writer_get_ready<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.ready getter")?;
        impls::writable_stream_default_writer::ready(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_get_ready_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, writable_stream_default_writer_get_ready::<E>) } }

fn writable_stream_default_writer_abort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.abort")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::writable_stream_default_writer::abort(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_abort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_writer_abort::<E>) } }

fn writable_stream_default_writer_close<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.close")?;
        impls::writable_stream_default_writer::close(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_close_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_writer_close::<E>) } }

fn writable_stream_default_writer_release_lock<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.releaseLock")?;
        impls::writable_stream_default_writer::release_lock(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_release_lock_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_writer_release_lock::<E>) } }

fn writable_stream_default_writer_write<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultWriterClass::<E>::DEF, "WritableStreamDefaultWriter.write")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::writable_stream_default_writer::write(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_write_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_writer_write::<E>) } }

fn writable_stream_default_writer_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::writable_stream_default_writer::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_writer_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_writer_constructor::<E>) } }

pub struct WritableStreamDefaultControllerClass<E>(PhantomData<E>);

impl<E: Engine> WritableStreamDefaultControllerClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "WritableStreamDefaultController",
        id: ClassId(77),
        last: ClassId(77),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "error", length: 0, call: unsafe { Bound::host_fn(writable_stream_default_controller_error_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn writable_stream_default_controller_error<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &WritableStreamDefaultControllerClass::<E>::DEF, "WritableStreamDefaultController.error")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::writable_stream_default_controller::error(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn writable_stream_default_controller_error_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, writable_stream_default_controller_error::<E>) } }

pub struct URLClass<E>(PhantomData<E>);

impl<E: Engine> URLClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "URL",
        id: ClassId(78),
        last: ClassId(78),
        parent: None,
        attributes: &[
            Attribute { name: "href", get: unsafe { Bound::host_fn(url_get_href_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_href_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "origin", get: unsafe { Bound::host_fn(url_get_origin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "protocol", get: unsafe { Bound::host_fn(url_get_protocol_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_protocol_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "username", get: unsafe { Bound::host_fn(url_get_username_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_username_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "password", get: unsafe { Bound::host_fn(url_get_password_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_password_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "host", get: unsafe { Bound::host_fn(url_get_host_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_host_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "hostname", get: unsafe { Bound::host_fn(url_get_hostname_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_hostname_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "port", get: unsafe { Bound::host_fn(url_get_port_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_port_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "pathname", get: unsafe { Bound::host_fn(url_get_pathname_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_pathname_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "search", get: unsafe { Bound::host_fn(url_get_search_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_search_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "searchParams", get: unsafe { Bound::host_fn(url_get_search_params_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Object, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "hash", get: unsafe { Bound::host_fn(url_get_hash_abi::<E>) }, set: Some(unsafe { Bound::host_fn(url_set_hash_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "toJSON", length: 0, call: unsafe { Bound::host_fn(url_to_json_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
            Operation { name: "toString", length: 0, call: unsafe { Bound::host_fn(url_to_string_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[
            Operation { name: "parse", length: 1, call: unsafe { Bound::host_fn(url_parse_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::NullableObject, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "canParse", length: 1, call: unsafe { Bound::host_fn(url_can_parse_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "createObjectURL", length: 1, call: unsafe { Bound::host_fn(url_create_object_url_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::String, effects: Effects::THROWS } },
            Operation { name: "revokeObjectURL", length: 1, call: unsafe { Bound::host_fn(url_revoke_object_url_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(url_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn url_get_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.href getter")?;
        impls::url::href(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_href::<E>) } }

fn url_set_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.href setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_href(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_href::<E>) } }

fn url_get_origin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.origin getter")?;
        impls::url::origin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_origin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_origin::<E>) } }

fn url_get_protocol<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.protocol getter")?;
        impls::url::protocol(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_protocol_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_protocol::<E>) } }

fn url_set_protocol<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.protocol setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_protocol(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_protocol_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_protocol::<E>) } }

fn url_get_username<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.username getter")?;
        impls::url::username(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_username_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_username::<E>) } }

fn url_set_username<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.username setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_username(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_username_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_username::<E>) } }

fn url_get_password<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.password getter")?;
        impls::url::password(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_password_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_password::<E>) } }

fn url_set_password<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.password setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_password(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_password_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_password::<E>) } }

fn url_get_host<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.host getter")?;
        impls::url::host(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_host_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_host::<E>) } }

fn url_set_host<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.host setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_host(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_host_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_host::<E>) } }

fn url_get_hostname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.hostname getter")?;
        impls::url::hostname(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_hostname_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_hostname::<E>) } }

fn url_set_hostname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.hostname setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_hostname(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_hostname_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_hostname::<E>) } }

fn url_get_port<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.port getter")?;
        impls::url::port(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_port_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_port::<E>) } }

fn url_set_port<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.port setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_port(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_port_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_port::<E>) } }

fn url_get_pathname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.pathname getter")?;
        impls::url::pathname(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_pathname_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_pathname::<E>) } }

fn url_set_pathname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.pathname setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_pathname(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_pathname_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_pathname::<E>) } }

fn url_get_search<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.search getter")?;
        impls::url::search(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_search_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_search::<E>) } }

fn url_set_search<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.search setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_search(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_search_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_search::<E>) } }

fn url_get_search_params<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.searchParams getter")?;
        impls::url::search_params(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_search_params_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_search_params::<E>) } }

fn url_get_hash<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.hash getter")?;
        impls::url::hash(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_get_hash_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_get_hash::<E>) } }

fn url_set_hash<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.hash setter")?;
        let value = cv::usv_string(e, h, value)?;
        impls::url::set_hash(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_set_hash_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, url_set_hash::<E>) } }

fn url_to_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.toJSON")?;
        impls::url::to_json(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_to_json_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_to_json::<E>) } }

fn url_to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLClass::<E>::DEF, "URL.toString")?;
        impls::url::to_string(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_to_string_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_to_string::<E>) } }

fn url_parse<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::url::parse(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_parse_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_parse::<E>) } }

fn url_can_parse<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::url::can_parse(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_can_parse_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_can_parse::<E>) } }

fn url_create_object_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::url::create_object_url(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_create_object_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_create_object_url::<E>) } }

fn url_revoke_object_url<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::url::revoke_object_url(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_revoke_object_url_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_revoke_object_url::<E>) } }

fn url_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::url::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_constructor::<E>) } }

pub struct URLSearchParamsClass<E>(PhantomData<E>);

impl<E: Engine> URLSearchParamsClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "URLSearchParams",
        id: ClassId(79),
        last: ClassId(79),
        parent: None,
        attributes: &[
            Attribute { name: "size", get: unsafe { Bound::host_fn(url_search_params_get_size_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "append", length: 2, call: unsafe { Bound::host_fn(url_search_params_append_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "delete", length: 1, call: unsafe { Bound::host_fn(url_search_params_delete_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "get", length: 1, call: unsafe { Bound::host_fn(url_search_params_get_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getAll", length: 1, call: unsafe { Bound::host_fn(url_search_params_get_all_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "has", length: 1, call: unsafe { Bound::host_fn(url_search_params_has_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Boolean, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "set", length: 2, call: unsafe { Bound::host_fn(url_search_params_set_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "sort", length: 0, call: unsafe { Bound::host_fn(url_search_params_sort_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "entries", length: 0, call: unsafe { Bound::host_fn(url_search_params_entries_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "keys", length: 0, call: unsafe { Bound::host_fn(url_search_params_keys_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "values", length: 0, call: unsafe { Bound::host_fn(url_search_params_values_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "forEach", length: 1, call: unsafe { Bound::host_fn(url_search_params_for_each_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::Any], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "toString", length: 0, call: unsafe { Bound::host_fn(url_search_params_to_string_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(url_search_params_constructor_abi::<E>) }),
        length: 0,
        error_prototype: false,
    };
}

fn url_search_params_get_size<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.size getter")?;
        impls::url_search_params::size(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_get_size_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, url_search_params_get_size::<E>) } }

fn url_search_params_append<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.append")?;
        cv::need(e, args, 2)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::usv_string(e, h, cv::arg::<E>(args, 1))?;
        impls::url_search_params::append(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_append_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_append::<E>) } }

fn url_search_params_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.delete")?;
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::url_search_params::delete(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_delete_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_delete::<E>) } }

fn url_search_params_get<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.get")?;
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        impls::url_search_params::get(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_get_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_get::<E>) } }

fn url_search_params_get_all<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.getAll")?;
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        impls::url_search_params::get_all(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_get_all_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_get_all::<E>) } }

fn url_search_params_has<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.has")?;
        cv::need(e, args, 1)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::url_search_params::has(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_has_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_has::<E>) } }

fn url_search_params_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.set")?;
        cv::need(e, args, 2)?;
        let a0 = cv::usv_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::usv_string(e, h, cv::arg::<E>(args, 1))?;
        impls::url_search_params::set(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_set::<E>) } }

fn url_search_params_sort<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.sort")?;
        impls::url_search_params::sort(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_sort_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_sort::<E>) } }

fn url_search_params_entries<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.entries")?;
        impls::url_search_params::entries(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_entries_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_entries::<E>) } }

fn url_search_params_keys<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.keys")?;
        impls::url_search_params::keys(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_keys_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_keys::<E>) } }

fn url_search_params_values<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.values")?;
        impls::url_search_params::values(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_values_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_values::<E>) } }

fn url_search_params_for_each<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.forEach")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::arg::<E>(args, 1);
        impls::url_search_params::for_each(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_for_each_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_for_each::<E>) } }

fn url_search_params_to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &URLSearchParamsClass::<E>::DEF, "URLSearchParams.toString")?;
        impls::url_search_params::to_string(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_to_string_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_to_string::<E>) } }

fn url_search_params_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let a0 = cv::arg::<E>(args, 0);
        impls::url_search_params::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn url_search_params_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, url_search_params_constructor::<E>) } }

pub struct LocationClass<E>(PhantomData<E>);

impl<E: Engine> LocationClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Location",
        id: ClassId(80),
        last: ClassId(80),
        parent: None,
        attributes: &[
            Attribute { name: "href", get: unsafe { Bound::host_fn(location_get_href_abi::<E>) }, set: Some(unsafe { Bound::host_fn(location_set_href_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Attribute { name: "origin", get: unsafe { Bound::host_fn(location_get_origin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "protocol", get: unsafe { Bound::host_fn(location_get_protocol_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "host", get: unsafe { Bound::host_fn(location_get_host_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "hostname", get: unsafe { Bound::host_fn(location_get_hostname_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "port", get: unsafe { Bound::host_fn(location_get_port_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "pathname", get: unsafe { Bound::host_fn(location_get_pathname_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "search", get: unsafe { Bound::host_fn(location_get_search_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "hash", get: unsafe { Bound::host_fn(location_get_hash_abi::<E>) }, set: Some(unsafe { Bound::host_fn(location_set_hash_abi::<E>) }), sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
        ],
        operations: &[
            Operation { name: "assign", length: 1, call: unsafe { Bound::host_fn(location_assign_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "replace", length: 1, call: unsafe { Bound::host_fn(location_replace_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "reload", length: 0, call: unsafe { Bound::host_fn(location_reload_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "toString", length: 0, call: unsafe { Bound::host_fn(location_to_string_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn location_get_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.href getter")?;
        impls::location::href(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_href::<E>) } }

fn location_set_href<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.href setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::location::set_href(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_set_href_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, location_set_href::<E>) } }

fn location_get_origin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.origin getter")?;
        impls::location::origin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_origin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_origin::<E>) } }

fn location_get_protocol<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.protocol getter")?;
        impls::location::protocol(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_protocol_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_protocol::<E>) } }

fn location_get_host<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.host getter")?;
        impls::location::host(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_host_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_host::<E>) } }

fn location_get_hostname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.hostname getter")?;
        impls::location::hostname(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_hostname_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_hostname::<E>) } }

fn location_get_port<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.port getter")?;
        impls::location::port(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_port_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_port::<E>) } }

fn location_get_pathname<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.pathname getter")?;
        impls::location::pathname(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_pathname_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_pathname::<E>) } }

fn location_get_search<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.search getter")?;
        impls::location::search(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_search_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_search::<E>) } }

fn location_get_hash<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.hash getter")?;
        impls::location::hash(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_get_hash_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, location_get_hash::<E>) } }

fn location_set_hash<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.hash setter")?;
        let value = cv::dom_string(e, h, value)?;
        impls::location::set_hash(e, h, this, value)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_set_hash_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::set(ctx, this, argv, argc, location_set_hash::<E>) } }

fn location_assign<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.assign")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::location::assign(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_assign_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, location_assign::<E>) } }

fn location_replace<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.replace")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::location::replace(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_replace_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, location_replace::<E>) } }

fn location_reload<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.reload")?;
        impls::location::reload(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_reload_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, location_reload::<E>) } }

fn location_to_string<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &LocationClass::<E>::DEF, "Location.toString")?;
        impls::location::to_string(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn location_to_string_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, location_to_string::<E>) } }

pub struct NavigatorClass<E>(PhantomData<E>);

impl<E: Engine> NavigatorClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Navigator",
        id: ClassId(81),
        last: ClassId(81),
        parent: None,
        attributes: &[
            Attribute { name: "appCodeName", get: unsafe { Bound::host_fn(navigator_get_app_code_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "appName", get: unsafe { Bound::host_fn(navigator_get_app_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "appVersion", get: unsafe { Bound::host_fn(navigator_get_app_version_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "platform", get: unsafe { Bound::host_fn(navigator_get_platform_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "product", get: unsafe { Bound::host_fn(navigator_get_product_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "productSub", get: unsafe { Bound::host_fn(navigator_get_product_sub_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "userAgent", get: unsafe { Bound::host_fn(navigator_get_user_agent_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "vendor", get: unsafe { Bound::host_fn(navigator_get_vendor_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "vendorSub", get: unsafe { Bound::host_fn(navigator_get_vendor_sub_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "language", get: unsafe { Bound::host_fn(navigator_get_language_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "languages", get: unsafe { Bound::host_fn(navigator_get_languages_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "onLine", get: unsafe { Bound::host_fn(navigator_get_on_line_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "cookieEnabled", get: unsafe { Bound::host_fn(navigator_get_cookie_enabled_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "pdfViewerEnabled", get: unsafe { Bound::host_fn(navigator_get_pdf_viewer_enabled_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "hardwareConcurrency", get: unsafe { Bound::host_fn(navigator_get_hardware_concurrency_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "maxTouchPoints", get: unsafe { Bound::host_fn(navigator_get_max_touch_points_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "webdriver", get: unsafe { Bound::host_fn(navigator_get_webdriver_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Boolean, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "javaEnabled", length: 0, call: unsafe { Bound::host_fn(navigator_java_enabled_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Boolean, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn navigator_get_app_code_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.appCodeName getter")?;
        impls::navigator::app_code_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_app_code_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_app_code_name::<E>) } }

fn navigator_get_app_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.appName getter")?;
        impls::navigator::app_name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_app_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_app_name::<E>) } }

fn navigator_get_app_version<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.appVersion getter")?;
        impls::navigator::app_version(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_app_version_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_app_version::<E>) } }

fn navigator_get_platform<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.platform getter")?;
        impls::navigator::platform(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_platform_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_platform::<E>) } }

fn navigator_get_product<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.product getter")?;
        impls::navigator::product(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_product_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_product::<E>) } }

fn navigator_get_product_sub<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.productSub getter")?;
        impls::navigator::product_sub(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_product_sub_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_product_sub::<E>) } }

fn navigator_get_user_agent<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.userAgent getter")?;
        impls::navigator::user_agent(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_user_agent_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_user_agent::<E>) } }

fn navigator_get_vendor<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.vendor getter")?;
        impls::navigator::vendor(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_vendor_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_vendor::<E>) } }

fn navigator_get_vendor_sub<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.vendorSub getter")?;
        impls::navigator::vendor_sub(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_vendor_sub_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_vendor_sub::<E>) } }

fn navigator_get_language<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.language getter")?;
        impls::navigator::language(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_language_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_language::<E>) } }

fn navigator_get_languages<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.languages getter")?;
        impls::navigator::languages(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_languages_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_languages::<E>) } }

fn navigator_get_on_line<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.onLine getter")?;
        impls::navigator::on_line(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_on_line_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_on_line::<E>) } }

fn navigator_get_cookie_enabled<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.cookieEnabled getter")?;
        impls::navigator::cookie_enabled(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_cookie_enabled_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_cookie_enabled::<E>) } }

fn navigator_get_pdf_viewer_enabled<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.pdfViewerEnabled getter")?;
        impls::navigator::pdf_viewer_enabled(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_pdf_viewer_enabled_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_pdf_viewer_enabled::<E>) } }

fn navigator_get_hardware_concurrency<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.hardwareConcurrency getter")?;
        impls::navigator::hardware_concurrency(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_hardware_concurrency_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_hardware_concurrency::<E>) } }

fn navigator_get_max_touch_points<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.maxTouchPoints getter")?;
        impls::navigator::max_touch_points(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_max_touch_points_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_max_touch_points::<E>) } }

fn navigator_get_webdriver<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.webdriver getter")?;
        impls::navigator::webdriver(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_get_webdriver_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, navigator_get_webdriver::<E>) } }

fn navigator_java_enabled<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &NavigatorClass::<E>::DEF, "Navigator.javaEnabled")?;
        impls::navigator::java_enabled(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn navigator_java_enabled_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, navigator_java_enabled::<E>) } }

pub struct ScreenClass<E>(PhantomData<E>);

impl<E: Engine> ScreenClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Screen",
        id: ClassId(82),
        last: ClassId(82),
        parent: None,
        attributes: &[
            Attribute { name: "availWidth", get: unsafe { Bound::host_fn(screen_get_avail_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "availHeight", get: unsafe { Bound::host_fn(screen_get_avail_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "width", get: unsafe { Bound::host_fn(screen_get_width_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "height", get: unsafe { Bound::host_fn(screen_get_height_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "colorDepth", get: unsafe { Bound::host_fn(screen_get_color_depth_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "pixelDepth", get: unsafe { Bound::host_fn(screen_get_pixel_depth_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn screen_get_avail_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.availWidth getter")?;
        impls::screen::avail_width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_avail_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_avail_width::<E>) } }

fn screen_get_avail_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.availHeight getter")?;
        impls::screen::avail_height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_avail_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_avail_height::<E>) } }

fn screen_get_width<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.width getter")?;
        impls::screen::width(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_width_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_width::<E>) } }

fn screen_get_height<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.height getter")?;
        impls::screen::height(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_height_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_height::<E>) } }

fn screen_get_color_depth<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.colorDepth getter")?;
        impls::screen::color_depth(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_color_depth_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_color_depth::<E>) } }

fn screen_get_pixel_depth<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &ScreenClass::<E>::DEF, "Screen.pixelDepth getter")?;
        impls::screen::pixel_depth(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn screen_get_pixel_depth_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, screen_get_pixel_depth::<E>) } }

pub struct HistoryClass<E>(PhantomData<E>);

impl<E: Engine> HistoryClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "History",
        id: ClassId(83),
        last: ClassId(83),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(history_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "state", get: unsafe { Bound::host_fn(history_get_state_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "go", length: 0, call: unsafe { Bound::host_fn(history_go_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::Undefined, effects: Effects::THROWS } },
            Operation { name: "back", length: 0, call: unsafe { Bound::host_fn(history_back_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "forward", length: 0, call: unsafe { Bound::host_fn(history_forward_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "pushState", length: 2, call: unsafe { Bound::host_fn(history_push_state_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::String, IdlType::NullableString], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "replaceState", length: 2, call: unsafe { Bound::host_fn(history_replace_state_abi::<E>) }, sig: Signature { args: &[IdlType::Any, IdlType::String, IdlType::NullableString], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn history_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.length getter")?;
        impls::history::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, history_get_length::<E>) } }

fn history_get_state<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.state getter")?;
        impls::history::state(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_get_state_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, history_get_state::<E>) } }

fn history_go<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.go")?;
        let a0 = cv::to_long(e, h, cv::arg::<E>(args, 0))?;
        impls::history::go(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_go_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, history_go::<E>) } }

fn history_back<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.back")?;
        impls::history::back(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_back_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, history_back::<E>) } }

fn history_forward<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.forward")?;
        impls::history::forward(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_forward_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, history_forward::<E>) } }

fn history_push_state<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.pushState")?;
        cv::need(e, args, 2)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 2))?;
        impls::history::push_state(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_push_state_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, history_push_state::<E>) } }

fn history_replace_state<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &HistoryClass::<E>::DEF, "History.replaceState")?;
        cv::need(e, args, 2)?;
        let a0 = cv::arg::<E>(args, 0);
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        let a2 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 2))?;
        impls::history::replace_state(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn history_replace_state_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, history_replace_state::<E>) } }

pub struct CryptoClass<E>(PhantomData<E>);

impl<E: Engine> CryptoClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Crypto",
        id: ClassId(84),
        last: ClassId(84),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "getRandomValues", length: 1, call: unsafe { Bound::host_fn(crypto_get_random_values_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Any, effects: Effects::THROWS } },
            Operation { name: "randomUUID", length: 0, call: unsafe { Bound::host_fn(crypto_random_uuid_abi::<E>) }, sig: Signature { args: &[], result: IdlType::String, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn crypto_get_random_values<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CryptoClass::<E>::DEF, "Crypto.getRandomValues")?;
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::crypto::get_random_values(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn crypto_get_random_values_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, crypto_get_random_values::<E>) } }

fn crypto_random_uuid<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &CryptoClass::<E>::DEF, "Crypto.randomUUID")?;
        impls::crypto::random_uuid(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn crypto_random_uuid_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, crypto_random_uuid::<E>) } }

pub struct PerformanceClass<E>(PhantomData<E>);

impl<E: Engine> PerformanceClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Performance",
        id: ClassId(85),
        last: ClassId(85),
        parent: None,
        attributes: &[
            Attribute { name: "timeOrigin", get: unsafe { Bound::host_fn(performance_get_time_origin_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "now", length: 0, call: unsafe { Bound::host_fn(performance_now_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Number, effects: Effects::NONE } },
            Operation { name: "getEntries", length: 0, call: unsafe { Bound::host_fn(performance_get_entries_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
            Operation { name: "getEntriesByType", length: 1, call: unsafe { Bound::host_fn(performance_get_entries_by_type_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "getEntriesByName", length: 1, call: unsafe { Bound::host_fn(performance_get_entries_by_name_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::NullableString], result: IdlType::Any, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "mark", length: 1, call: unsafe { Bound::host_fn(performance_mark_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "clearMarks", length: 0, call: unsafe { Bound::host_fn(performance_clear_marks_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "measure", length: 1, call: unsafe { Bound::host_fn(performance_measure_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::Any, IdlType::NullableString], result: IdlType::Object, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "clearMeasures", length: 0, call: unsafe { Bound::host_fn(performance_clear_measures_abi::<E>) }, sig: Signature { args: &[IdlType::NullableString], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn performance_get_time_origin<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.timeOrigin getter")?;
        impls::performance::time_origin(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_get_time_origin_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_get_time_origin::<E>) } }

fn performance_now<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.now")?;
        impls::performance::now(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_now_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_now::<E>) } }

fn performance_get_entries<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.getEntries")?;
        impls::performance::get_entries(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_get_entries_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_get_entries::<E>) } }

fn performance_get_entries_by_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.getEntriesByType")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::performance::get_entries_by_type(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_get_entries_by_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_get_entries_by_type::<E>) } }

fn performance_get_entries_by_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.getEntriesByName")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 1))?;
        impls::performance::get_entries_by_name(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_get_entries_by_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_get_entries_by_name::<E>) } }

fn performance_mark<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.mark")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::performance::mark(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_mark_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_mark::<E>) } }

fn performance_clear_marks<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.clearMarks")?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        impls::performance::clear_marks(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_clear_marks_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_clear_marks::<E>) } }

fn performance_measure<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.measure")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        let a2 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 2))?;
        impls::performance::measure(e, h, this, a0, a1, a2)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_measure_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_measure::<E>) } }

fn performance_clear_measures<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceClass::<E>::DEF, "Performance.clearMeasures")?;
        let a0 = cv::dom_string_or_null(e, h, cv::arg::<E>(args, 0))?;
        impls::performance::clear_measures(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_clear_measures_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_clear_measures::<E>) } }

pub struct PerformanceEntryClass<E>(PhantomData<E>);

impl<E: Engine> PerformanceEntryClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "PerformanceEntry",
        id: ClassId(86),
        last: ClassId(88),
        parent: None,
        attributes: &[
            Attribute { name: "name", get: unsafe { Bound::host_fn(performance_entry_get_name_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "entryType", get: unsafe { Bound::host_fn(performance_entry_get_entry_type_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::String, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "startTime", get: unsafe { Bound::host_fn(performance_entry_get_start_time_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
            Attribute { name: "duration", get: unsafe { Bound::host_fn(performance_entry_get_duration_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "toJSON", length: 0, call: unsafe { Bound::host_fn(performance_entry_to_json_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn performance_entry_get_name<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceEntryClass::<E>::DEF, "PerformanceEntry.name getter")?;
        impls::performance_entry::name(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_entry_get_name_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_entry_get_name::<E>) } }

fn performance_entry_get_entry_type<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceEntryClass::<E>::DEF, "PerformanceEntry.entryType getter")?;
        impls::performance_entry::entry_type(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_entry_get_entry_type_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_entry_get_entry_type::<E>) } }

fn performance_entry_get_start_time<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceEntryClass::<E>::DEF, "PerformanceEntry.startTime getter")?;
        impls::performance_entry::start_time(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_entry_get_start_time_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_entry_get_start_time::<E>) } }

fn performance_entry_get_duration<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceEntryClass::<E>::DEF, "PerformanceEntry.duration getter")?;
        impls::performance_entry::duration(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_entry_get_duration_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_entry_get_duration::<E>) } }

fn performance_entry_to_json<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceEntryClass::<E>::DEF, "PerformanceEntry.toJSON")?;
        impls::performance_entry::to_json(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_entry_to_json_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_entry_to_json::<E>) } }

pub struct PerformanceMarkClass<E>(PhantomData<E>);

impl<E: Engine> PerformanceMarkClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "PerformanceMark",
        id: ClassId(87),
        last: ClassId(87),
        parent: Some(&PerformanceEntryClass::<E>::DEF),
        attributes: &[
            Attribute { name: "detail", get: unsafe { Bound::host_fn(performance_mark_get_detail_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(performance_mark_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn performance_mark_get_detail<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceMarkClass::<E>::DEF, "PerformanceMark.detail getter")?;
        impls::performance_mark::detail(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_mark_get_detail_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_mark_get_detail::<E>) } }

fn performance_mark_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::arg::<E>(args, 1);
        impls::performance_mark::constructor(e, h, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_mark_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_mark_constructor::<E>) } }

pub struct PerformanceMeasureClass<E>(PhantomData<E>);

impl<E: Engine> PerformanceMeasureClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "PerformanceMeasure",
        id: ClassId(88),
        last: ClassId(88),
        parent: Some(&PerformanceEntryClass::<E>::DEF),
        attributes: &[
            Attribute { name: "detail", get: unsafe { Bound::host_fn(performance_measure_get_detail_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Any, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };
}

fn performance_measure_get_detail<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceMeasureClass::<E>::DEF, "PerformanceMeasure.detail getter")?;
        impls::performance_measure::detail(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_measure_get_detail_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, performance_measure_get_detail::<E>) } }

pub struct PerformanceObserverClass<E>(PhantomData<E>);

impl<E: Engine> PerformanceObserverClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "PerformanceObserver",
        id: ClassId(89),
        last: ClassId(89),
        parent: None,
        attributes: &[],
        operations: &[
            Operation { name: "observe", length: 0, call: unsafe { Bound::host_fn(performance_observer_observe_abi::<E>) }, sig: Signature { args: &[IdlType::Any], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS).with(Effects::WRITES) } },
            Operation { name: "disconnect", length: 0, call: unsafe { Bound::host_fn(performance_observer_disconnect_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
            Operation { name: "takeRecords", length: 0, call: unsafe { Bound::host_fn(performance_observer_take_records_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Any, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: None,
        ops: Some(&SideOps::<E>::OPS),
        constructor: Some(unsafe { Bound::host_fn(performance_observer_constructor_abi::<E>) }),
        length: 1,
        error_prototype: false,
    };
}

fn performance_observer_observe<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceObserverClass::<E>::DEF, "PerformanceObserver.observe")?;
        let a0 = cv::arg::<E>(args, 0);
        impls::performance_observer::observe(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_observer_observe_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_observer_observe::<E>) } }

fn performance_observer_disconnect<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceObserverClass::<E>::DEF, "PerformanceObserver.disconnect")?;
        impls::performance_observer::disconnect(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_observer_disconnect_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_observer_disconnect::<E>) } }

fn performance_observer_take_records<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &PerformanceObserverClass::<E>::DEF, "PerformanceObserver.takeRecords")?;
        impls::performance_observer::take_records(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_observer_take_records_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_observer_take_records::<E>) } }

fn performance_observer_constructor<E: Engine>(e: &mut E, h: &mut DomHost<E>, _this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        cv::need(e, args, 1)?;
        let a0 = cv::arg::<E>(args, 0);
        impls::performance_observer::constructor(e, h, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn performance_observer_constructor_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, performance_observer_constructor::<E>) } }

pub struct StorageClass<E>(PhantomData<E>);

impl<E: Engine> StorageClass<E> {
    // SAFETY: every shell in the table reads its context as E and DomHost<E>
    pub const DEF: ClassDef<E, DomHost<E>> = ClassDef {
        name: "Storage",
        id: ClassId(90),
        last: ClassId(90),
        parent: None,
        attributes: &[
            Attribute { name: "length", get: unsafe { Bound::host_fn(storage_get_length_abi::<E>) }, set: None, sig: AttributeSig { ty: IdlType::Number, get: Effects::NONE, set: Effects::NONE } },
        ],
        operations: &[
            Operation { name: "key", length: 1, call: unsafe { Bound::host_fn(storage_key_abi::<E>) }, sig: Signature { args: &[IdlType::Number], result: IdlType::NullableString, effects: Effects::THROWS } },
            Operation { name: "getItem", length: 1, call: unsafe { Bound::host_fn(storage_get_item_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::NullableString, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "setItem", length: 2, call: unsafe { Bound::host_fn(storage_set_item_abi::<E>) }, sig: Signature { args: &[IdlType::String, IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "removeItem", length: 1, call: unsafe { Bound::host_fn(storage_remove_item_abi::<E>) }, sig: Signature { args: &[IdlType::String], result: IdlType::Undefined, effects: Effects::RUNS_SCRIPT.with(Effects::THROWS) } },
            Operation { name: "clear", length: 0, call: unsafe { Bound::host_fn(storage_clear_abi::<E>) }, sig: Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE } },
        ],
        statics: &[],
        constants: &[],
        interceptors: Some(&Self::INTERCEPTORS),
        ops: Some(&SideOps::<E>::OPS),
        constructor: None,
        length: 0,
        error_prototype: false,
    };

    // SAFETY: as for DEF
    const INTERCEPTORS: Interceptors<E, DomHost<E>> = Interceptors {
        index: None,
        length: None,
        named: Some(unsafe { Bound::named(storage_named_abi::<E>) }),
        names: None,
        iterable: false,
        map: Some(NamedMap {
            set: unsafe { Bound::named_set(storage_named_set_abi::<E>) },
            delete: unsafe { Bound::named_delete(storage_named_delete_abi::<E>) },
            names: unsafe { Bound::names(storage_names_abi::<E>) },
            override_builtins: false,
        }),
    };
}

fn storage_named<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage named getter")?;
        let name = e.as_string(name).expect("a property name");
        impls::storage::named_get(e, h, this, name).map(lists::OrAbsent)
    })
}

// SAFETY: called as the named getter of its table
unsafe extern "C" fn storage_named_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, storage_named::<E>) } }

fn storage_named_set<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value, value: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage named setter")?;
        let name = e.as_string(name).expect("a property name");
        let value = cv::dom_string(e, h, value)?;
        impls::storage::named_set(e, h, this, name, value)
    })
}

// SAFETY: called as the named setter of its table
unsafe extern "C" fn storage_named_set_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64, value: u64) -> u64 { unsafe { shell::named_set(ctx, this, name, value, storage_named_set::<E>) } }

fn storage_named_delete<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, name: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage named deleter")?;
        let name = e.as_string(name).expect("a property name");
        impls::storage::named_delete(e, h, this, name)
    })
}

// SAFETY: called as the named deleter of its table
unsafe extern "C" fn storage_named_delete_abi<E: Engine>(ctx: *mut Ctx, this: u64, name: u64) -> u64 { unsafe { shell::named(ctx, this, name, storage_named_delete::<E>) } }

fn storage_names<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage named property names")?;
        impls::storage::supported_names(e, h, this)
    })
}

// SAFETY: called as the names of its table
unsafe extern "C" fn storage_names_abi<E: Engine>(ctx: *mut Ctx, this: u64) -> u64 { unsafe { shell::get(ctx, this, storage_names::<E>) } }

fn storage_get_length<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.length getter")?;
        impls::storage::length(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_get_length_abi<E: Engine>(ctx: *mut Ctx, this: u64, _: *const u64, _: usize) -> u64 { unsafe { shell::get(ctx, this, storage_get_length::<E>) } }

fn storage_key<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.key")?;
        cv::need(e, args, 1)?;
        let a0 = cv::to_uint32(e, h, cv::arg::<E>(args, 0))?;
        impls::storage::key(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_key_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, storage_key::<E>) } }

fn storage_get_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.getItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::storage::get_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_get_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, storage_get_item::<E>) } }

fn storage_set_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.setItem")?;
        cv::need(e, args, 2)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        let a1 = cv::dom_string(e, h, cv::arg::<E>(args, 1))?;
        impls::storage::set_item(e, h, this, a0, a1)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_set_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, storage_set_item::<E>) } }

fn storage_remove_item<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.removeItem")?;
        cv::need(e, args, 1)?;
        let a0 = cv::dom_string(e, h, cv::arg::<E>(args, 0))?;
        impls::storage::remove_item(e, h, this, a0)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_remove_item_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, storage_remove_item::<E>) } }

fn storage_clear<E: Engine>(e: &mut E, h: &mut DomHost<E>, this: E::Value, _args: &[E::Value]) -> Owned<E::Value> {
    cv::run(e, h, |e, h| {
        let this = cv::this_side(e, h, this, &StorageClass::<E>::DEF, "Storage.clear")?;
        impls::storage::clear(e, h, this)
    })
}

// SAFETY: called as the host function of its table entry
unsafe extern "C" fn storage_clear_abi<E: Engine>(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64 { unsafe { shell::op(ctx, this, argv, argc, storage_clear::<E>) } }
