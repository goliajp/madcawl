//! Host classes: the static tables made from Web IDL.
//!
//! The members' functions are C-ABI ([`HostFn`]), whatever the engine
//! is written in: the bindings generate a thin shell per member that
//! takes the words and calls the Rust glue.

use std::{ffi::c_void, marker::PhantomData};

use crate::engine::Engine;
use crate::named::{NamedDeleter, NamedMap, NamedNames, NamedSetter};
use crate::sig::{AttributeSig, Signature};
use crate::value::HostRef;

/// A class id. Ids are given in preorder over the inheritance tree, so
/// the classes derived from a class (and the class itself) are the ids
/// from its own to its `last`: a brand check is one range compare.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClassId(pub u16);

/// What a host function gets besides `this` and its arguments: the
/// isolate and the host it was called with, as the engine passed them
/// down, and the called function's data word. Made by the engine for
/// one call, valid for that call.
///
/// The engine owns it, and the host keeps no pointer to it past the
/// call. Its fields are only ever added to, never changed or reordered,
/// so that what a host function needs later (the callee) comes here
/// without touching [`HostFn`] or the generated shells; outside this
/// crate it is made only by [`Ctx::new`], so adding a field breaks no
/// one.
#[repr(C)]
#[non_exhaustive]
pub struct Ctx {
    pub engine: *mut c_void,
    pub host: *mut c_void,
    /// The word given to [`Engine::new_function`] for the function
    /// called; 0 for a class table's members.
    pub data: u64,
}

impl Ctx {
    pub fn new<E: Engine, H: 'static>(e: &mut E, h: &mut H, data: u64) -> Ctx {
        Ctx {
            engine: std::ptr::from_mut(e).cast(),
            host: std::ptr::from_mut(h).cast(),
            data,
        }
    }

    /// The isolate and the host.
    ///
    /// # Safety
    /// `ctx` was made by [`Ctx::new`] from an `&mut E` and an `&mut H`
    /// for the call in progress, and the caller does not use those two
    /// while the result is alive.
    pub unsafe fn parts<'a, E, H>(ctx: *mut Ctx) -> (&'a mut E, &'a mut H) {
        // SAFETY: the caller's
        unsafe { (&mut *(*ctx).engine.cast::<E>(), &mut *(*ctx).host.cast::<H>()) }
    }
}

/// A host function, a getter or a setter, as the class tables hold
/// them: the C calling convention, so that compiled code can call the
/// pointer directly.
///
/// `this` and the `argc` words at `argv` are values as
/// [`Engine::to_bits`] gives them, borrowed for the call; a getter gets
/// no arguments and a setter one. The result carries a count, or is
/// the bits of [`Engine::thrown`] with the exception registered in the
/// engine.
///
/// A panic that reaches the end of one of these functions aborts the
/// process, as for any `extern "C"` function: it cannot unwind into the
/// engine, and a test's `should_panic` does not catch it.
///
/// # Safety
/// Called with a `ctx` made from the engine and host types it was
/// bound to ([`Bound`]), and `argc` readable words at `argv`.
pub type HostFn =
    unsafe extern "C" fn(ctx: *mut Ctx, this: u64, argv: *const u64, argc: usize) -> u64;

/// A getter: a [`HostFn`] called with no arguments.
pub type Getter = HostFn;

/// A setter: a [`HostFn`] called with the value as its one argument;
/// its result is undefined or thrown.
pub type Setter = HostFn;

/// `(ctx, this, index) -> value`, under the rules of [`HostFn`], or the
/// bits of [`Engine::absent`] for no such index.
pub type IndexGetter = unsafe extern "C" fn(ctx: *mut Ctx, this: u64, index: u32) -> u64;

/// `(ctx, this) -> how many indices`.
pub type Length = unsafe extern "C" fn(ctx: *mut Ctx, this: u64) -> u32;

/// `(ctx, this, name) -> value` for a name that is no index (a string
/// value, borrowed), as [`IndexGetter`].
pub type NamedGetter = unsafe extern "C" fn(ctx: *mut Ctx, this: u64, name: u64) -> u64;

/// A C-ABI function bound to engine type `E` and host type `H`: what a
/// class table of `ClassDef<E, H>` and [`Engine::new_function`] take.
/// The function reads its [`Ctx`] as those two types, which nothing in
/// its pointer type says; the binding is where that is asserted, once,
/// so that a table or a function of one host type cannot be handed to
/// another.
///
/// ```
/// use madcawl_js::{Bound, Ctx, Effects, HostFn, IdlType, Operation, Signature};
/// struct Engine;
/// struct HostX;
/// unsafe extern "C" fn f(_: *mut Ctx, _: u64, _: *const u64, _: usize) -> u64 {
///     0
/// }
/// const SIG: Signature = Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE };
/// // SAFETY: f reads nothing from its context
/// let b: Bound<HostFn, Engine, HostX> = unsafe { Bound::host_fn(f) };
/// let _op: Operation<Engine, HostX> = Operation { name: "f", length: 0, call: b, sig: SIG };
/// ```
///
/// A function bound to one host type does not fit a table of another:
///
/// ```compile_fail
/// use madcawl_js::{Bound, Ctx, Effects, HostFn, IdlType, Operation, Signature};
/// struct Engine;
/// struct HostX;
/// struct HostY;
/// unsafe extern "C" fn f(_: *mut Ctx, _: u64, _: *const u64, _: usize) -> u64 {
///     0
/// }
/// const SIG: Signature = Signature { args: &[], result: IdlType::Undefined, effects: Effects::NONE };
/// let b: Bound<HostFn, Engine, HostX> = unsafe { Bound::host_fn(f) };
/// let _op: Operation<Engine, HostY> = Operation { name: "f", length: 0, call: b, sig: SIG };
/// ```
///
/// and binding is unsafe:
///
/// ```compile_fail
/// use madcawl_js::{Bound, Ctx, HostFn};
/// struct Engine;
/// struct HostX;
/// unsafe extern "C" fn f(_: *mut Ctx, _: u64, _: *const u64, _: usize) -> u64 {
///     0
/// }
/// let _b: Bound<HostFn, Engine, HostX> = Bound::host_fn(f);
/// ```
pub struct Bound<F, E, H> {
    f: F,
    of: PhantomData<fn(&mut E, &mut H)>,
}

impl<F: Copy, E, H> Bound<F, E, H> {
    pub fn get(&self) -> F {
        self.f
    }
}

impl<F: Copy, E, H> Clone for Bound<F, E, H> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F: Copy, E, H> Copy for Bound<F, E, H> {}

impl<E, H> Bound<HostFn, E, H> {
    /// # Safety
    /// `f` reads `ctx` as an `E` and an `H` ([`Ctx::parts::<E, H>`]).
    pub const unsafe fn host_fn(f: HostFn) -> Self {
        Bound { f, of: PhantomData }
    }
}

macro_rules! bind {
    ($($ty:ty => $name:ident),*) => {$(
        impl<E, H> Bound<$ty, E, H> {
            /// # Safety
            /// As for [`Bound::host_fn`].
            pub const unsafe fn $name(f: $ty) -> Self {
                Bound { f, of: PhantomData }
            }
        }
    )*};
}

bind!(IndexGetter => index, Length => length, NamedGetter => named, NamedSetter => named_set, NamedDeleter => named_delete, NamedNames => names);

pub struct Attribute<E: 'static, H: 'static> {
    pub name: &'static str,
    pub get: Bound<Getter, E, H>,
    /// `None` for a readonly attribute.
    pub set: Option<Bound<Setter, E, H>>,
    pub sig: AttributeSig,
}

pub struct Operation<E: 'static, H: 'static> {
    pub name: &'static str,
    /// The function's `length`: its required arguments.
    pub length: u8,
    pub call: Bound<HostFn, E, H>,
    pub sig: Signature,
}

pub struct Constant {
    pub name: &'static str,
    pub value: f64,
}

/// Indexed and named property interception (collections, `window`'s
/// named access). When a getter has no such property it returns the
/// bits of [`Engine::absent`], and lookup continues on the class's
/// static members. A class with an index getter and a length has
/// `%Array.prototype.values%` as its prototype object's
/// `@@iterator`, as Web IDL gives it. The named getter is asked only
/// for a name the object and its prototypes do not have.
pub struct Interceptors<E: 'static, H: 'static> {
    pub index: Option<Bound<IndexGetter, E, H>>,
    pub length: Option<Bound<Length, E, H>>,
    pub named: Option<Bound<NamedGetter, E, H>>,
    /// The supported property names beside an index getter, a new array
    /// of strings in order: listed as own keys after the indices, those
    /// the object or a prototype has left out.
    pub names: Option<Bound<NamedNames, E, H>>,
    /// A value iterator (`iterable<T>`): `entries`, `keys`, `values` and `forEach` are `Array.prototype`'s too.
    pub iterable: bool,
    /// A named property map without indices ([`NamedMap`]).
    pub map: Option<NamedMap<E, H>>,
}

/// What the collector and the wrapper protocol ask of a host object.
///
/// `traverse` reports every counted edge out of `obj` exactly once:
/// one reported too few leaks a cycle, one too many frees a live
/// object. It runs on the isolate's thread inside a collection and must
/// not run script, allocate engine objects, make wrappers, change a
/// count or change an edge. `unlink` gives up the edges of an object
/// found to be garbage; the object stays usable until the batch ends,
/// since others in its cycle may still read it. It runs no script and
/// makes no wrapper (it gets no engine to do either with). `can_skip` says the
/// object is certainly alive (a node in an active document), so the
/// collector does not enter it.
pub struct HostOps<E: Engine, H: 'static> {
    pub traverse: fn(&H, HostRef, &mut <E as Engine>::Tracer),
    pub unlink: fn(&mut H, HostRef, &mut <E as Engine>::Unlinker),
    pub can_skip: fn(&H, HostRef) -> bool,
    /// The wrapper of `obj` gained state script could observe (an own
    /// property, use as a weak key or target, a changed prototype, a
    /// frozen or sealed object). The engine has added one count to the
    /// wrapper for the edge from `obj`; the host marks the edge as
    /// strong and reports it from then on.
    pub wrapper_needs_preserve: fn(&mut H, HostRef),
    /// The wrapper of `obj` is gone: the host clears its wrapper word and
    /// gives up the count the wrapper held on `obj`.
    pub wrapper_died: fn(&mut H, HostRef),
}

pub struct ClassDef<E: Engine, H: 'static> {
    pub name: &'static str,
    pub id: ClassId,
    /// The highest id among the classes derived from this one.
    pub last: ClassId,
    pub parent: Option<&'static ClassDef<E, H>>,
    pub attributes: &'static [Attribute<E, H>],
    pub operations: &'static [Operation<E, H>],
    /// The static operations, members of the interface object.
    pub statics: &'static [Operation<E, H>],
    pub constants: &'static [Constant],
    pub interceptors: Option<&'static Interceptors<E, H>>,
    /// The host object callbacks; a class without them uses its
    /// parent's.
    pub ops: Option<&'static HostOps<E, H>>,
    /// What `new` on the interface object calls, with undefined as
    /// `this`; it returns the new wrapper. `None`: constructing throws a
    /// TypeError, as calling the interface object always does.
    pub constructor: Option<Bound<HostFn, E, H>>,
    /// The interface object's `length`: the arguments the constructor
    /// requires, 0 without one.
    pub length: u32,
    /// The interface prototype object inherits from `%Error.prototype%`
    /// (`DOMException`) instead of `%Object.prototype%`; only for a
    /// class without a parent.
    pub error_prototype: bool,
}

impl<E: Engine, H: 'static> ClassDef<E, H> {
    /// Whether an object of class `id` is an instance of this class.
    pub fn contains(&self, id: ClassId) -> bool {
        self.id <= id && id <= self.last
    }

    pub fn host_ops(&self) -> &'static HostOps<E, H> {
        let mut c = self;
        loop {
            if let Some(ops) = c.ops {
                return ops;
            }
            c = c.parent.expect("a host class with host object callbacks");
        }
    }

    /// This class and its ancestors, nearest first.
    pub fn chain(&'static self) -> impl Iterator<Item = &'static ClassDef<E, H>> {
        std::iter::successors(Some(self), |c| c.parent)
    }
}
