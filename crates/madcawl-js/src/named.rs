//! The calls of a named property map's interceptors (`DOMStringMap`),
//! beside its named getter ([`crate::NamedGetter`]).

use crate::class::{Bound, Ctx};

/// `(ctx, this, name, value) -> undefined or thrown`: a named property
/// setter, given the name (a string value) and the value, both borrowed.
pub type NamedSetter = unsafe extern "C" fn(ctx: *mut Ctx, this: u64, name: u64, value: u64) -> u64;

/// `(ctx, this, name) -> true, false or thrown`: a named property
/// deleter, false when `name` is no supported property name (nothing
/// was deleted).
pub type NamedDeleter = unsafe extern "C" fn(ctx: *mut Ctx, this: u64, name: u64) -> u64;

/// `(ctx, this) -> array or thrown`: the supported property names, in
/// order, as a new array of strings.
pub type NamedNames = unsafe extern "C" fn(ctx: *mut Ctx, this: u64) -> u64;

/// A named property map without indices (`DOMStringMap`, `Storage`): the
/// named getter is asked before the object's own properties and its
/// prototypes, a write to any string name goes to the setter, a delete to
/// the deleter (and on to the object's own properties when it answers
/// false), and the names are listed as the object's own keys.
pub struct NamedMap<E: 'static, H: 'static> {
    pub set: Bound<NamedSetter, E, H>,
    pub delete: Bound<NamedDeleter, E, H>,
    pub names: Bound<NamedNames, E, H>,
    /// `[LegacyOverrideBuiltIns]`: when false, a name any object on the
    /// prototype chain has is not visible, as Web IDL has it: a read
    /// finds the chain's property, the names listed leave it out, and a
    /// delete of it is the ordinary one, the deleter not asked.
    pub override_builtins: bool,
}
