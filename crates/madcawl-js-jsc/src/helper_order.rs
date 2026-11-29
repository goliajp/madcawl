//! The order of the realm's script helpers: each is the index of one
//! in the array the helper scripts return, taken in turn.

/// The helpers, in the order the scripts return them.
#[derive(Clone, Copy)]
pub(crate) enum Helper {
    Accessor = 0,
    Method = 1,
    Constant = 2,
    Interface = 3,
    Error = 4,
    EnqueueAll = 5,
    WeakRef = 6,
    Deref = 7,
    FunctionProto = 8,
    ObjectProto = 9,
    Call = 10,
    Group = 11,
    Ungroup = 12,
    DerefAll = 13,
    Constructor = 14,
    ErrorProto = 15,
    Iterable = 16,
    ErrorInfo = 17,
    IteratorOf = 18,
    Lazy = 19,
    // made by `WINDOW_HELPERS` (`window_helpers.rs`)
    Proxy = 20,
    Handler = 21,
    Named = 22,
    CrossOrigin = 23,
    // made by `DATA_HELPERS` (`data_helpers.rs`)
    ViewRange = 24,
    OwnEntries = 25,
    ArrayValues = 26,
    Clone = 27,
    Json = 28,
    React = 29,
    Freeze = 30,
    OwnData = 31,
}

impl Helper {
    /// The last of those `HELPERS` makes; `WINDOW_HELPERS` makes those
    /// up to `LAST_OF_WINDOW`, and `DATA_HELPERS` the rest.
    pub(crate) const LAST_OF_FIRST: Helper = Helper::Lazy;
    pub(crate) const LAST_OF_WINDOW: Helper = Helper::CrossOrigin;
    pub(crate) const LAST: Helper = Helper::OwnData;
}
