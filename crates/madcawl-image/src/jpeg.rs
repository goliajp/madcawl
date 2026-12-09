//! jpeg decoding (not written yet).

use crate::{Error, Image, Limits};

pub(crate) fn size(_bytes: &[u8]) -> Result<(u32, u32), Error> {
    Err(Error::Unsupported)
}

pub(crate) fn decode(_bytes: &[u8], _limits: Limits) -> Result<Image, Error> {
    Err(Error::Unsupported)
}
