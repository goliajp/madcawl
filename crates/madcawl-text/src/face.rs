//! What both implementations of faces share: a face's identity and its vertical metrics.

/// A face, by its index in [`crate::Fonts`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct FaceId(pub u32);

/// Vertical metrics in em units (multiply by the font size for pixels).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Metrics {
    pub ascent: f32,
    pub descent: f32,
    pub leading: f32,
    pub x_height: f32,
    pub cap_height: f32,
    pub underline_position: f32,
    pub underline_thickness: f32,
    pub units_per_em: u32,
}
