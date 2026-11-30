//! The Metal side: one pipeline, an instance buffer reused frame to
//! frame, the pane's atlas pages as textures over the atlases' own
//! memory, and the pane's current list, a copy checked once per commit.
//!
//! What one pane costs the GPU beyond its target textures: the atlases'
//! pages alias the shared memory the display end made (at most
//! `atlas::MAX_PAGE_BYTES`, 64 MiB, for both), and the instance buffer
//! is at most `MAX_INSTANCES` instances of 96 bytes, 6 MiB, sized to the
//! frames drawn: it shrinks when a frame needs a quarter of it, and
//! [`Compositor::release`] lets it go for a pane not shown.

use std::time::Duration;

use madcawl_wire::atlas;
use madcawl_wire::dlist::{self, Header};
use madcawl_wire::dlist_check::{AtlasShape, ListError, check};

use crate::instances::{Builder, Instance, MAX_COVER, MAX_INSTANCES, View, premul};
use crate::objc::*;

/// The caps a frame is drawn under. A frame that reaches a cap is cut
/// there, and one that is cut or over budget makes the pane draw every
/// other frame until one is neither: the pane is slower, the others are
/// not held up.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// At most [`MAX_INSTANCES`]
    pub max_instances: usize,
    /// The pixels a frame's instances cover together, in areas of the
    /// view: this caps the GPU's time on a frame before it is spent.
    /// Each covered pixel is a fragment and a blend; at 8 a pane of 3000
    /// by 2000 pixels draws at most 48 million
    pub max_cover: f32,
    /// A frame whose GPU time is past this is over budget
    pub budget: Duration,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_instances: MAX_INSTANCES, max_cover: MAX_COVER, budget: Duration::from_millis(4) }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Stats {
    pub header: Header,
    pub instances: usize,
    pub batches: usize,
    /// A cap was reached and the rest of the list left out
    pub cut: bool,
    /// The pixels covered, in areas of the view
    pub cover: f32,
    pub gpu: Duration,
    pub over_budget: bool,
    /// Nothing was drawn: the frame before was cut or over budget, and
    /// the target still holds it
    pub skipped: bool,
}

#[derive(Debug)]
pub enum DrawError {
    List(ListError),
    /// No list has passed the check since the atlases were bound
    NoList,
    Target(String),
    Gpu(String),
}

impl std::fmt::Display for DrawError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DrawError::List(e) => write!(f, "{e}"),
            DrawError::NoList => write!(f, "no list to draw"),
            DrawError::Target(e) => write!(f, "the target: {e}"),
            DrawError::Gpu(e) => write!(f, "the GPU: {e}"),
        }
    }
}

impl std::error::Error for DrawError {}

struct Atlas {
    pages: Vec<Owned>,
    shape: AtlasShape,
    _buffer: Owned,
}

/// One pane's compositor: its atlases, its current list and what
/// drawing it needs from frame to frame.
pub struct Compositor {
    device: Owned,
    queue: Owned,
    pipeline: Owned,
    dummy: Owned,
    builder: Builder,
    instances: Option<(Owned, usize)>,
    atlases: [Option<Atlas>; atlas::PER_PANE as usize],
    /// The current list, a copy that passed the check, and its header
    list: Vec<u8>,
    header: Option<Header>,
    /// Where a new list is copied and checked, so a bad one leaves the
    /// current one in place
    spare: Vec<u8>,
    skip_next: bool,
    pub limits: Limits,
}

/// The largest instance buffer, 64 KiB pages.
const MAX_INSTANCE_BYTES: usize = (MAX_INSTANCES * std::mem::size_of::<Instance>()).next_multiple_of(1 << 16);

/// The size of a memory page, which memory a buffer is made over must
/// be aligned to.
const VM_PAGE: usize = 16384;

fn texture_desc(format: usize, w: usize, h: usize, usage: usize) -> Id {
    // SAFETY: a class method returning an autoreleased descriptor
    unsafe {
        let d = send!(class("MTLTextureDescriptor\0"), "texture2DDescriptorWithPixelFormat:width:height:mipmapped:",
            format => usize, w => usize, h => usize, false => bool; Id);
        send!(d, "setUsage:", usage => usize; ());
        send!(d, "setStorageMode:", STORAGE_SHARED => usize; ());
        d
    }
}

impl Compositor {
    /// A compositor on the system's default GPU, with a queue of its own.
    pub fn system() -> Result<Compositor, String> {
        let _pool = Pool::new();
        // SAFETY: the device is owned once made; the queue is made on it
        unsafe {
            let device = Owned::new(MTLCreateSystemDefaultDevice(), "MTLCreateSystemDefaultDevice")?;
            let queue = Owned::new(send!(device.0, "newCommandQueue"; Id), "newCommandQueue")?;
            Compositor::new(device.0, queue.0)
        }
    }

    /// A compositor drawing with `device` on `queue`, which it retains.
    ///
    /// # Safety
    /// `device` is a live `MTLDevice` and `queue` a live
    /// `MTLCommandQueue` of it.
    pub unsafe fn new(device: Id, queue: Id) -> Result<Compositor, String> {
        let _pool = Pool::new();
        // SAFETY: as the caller promises; every object made is owned once
        unsafe {
            let (device, queue) = (Owned::retain(device), Owned::retain(queue));
            let mut err = NIL;
            let lib = send!(device.0, "newLibraryWithSource:options:error:", ns_string(crate::shader::SOURCE) => Id, NIL => Id, &mut err => *mut Id; Id);
            let lib = Owned::new(lib, "compiling the shaders").map_err(|e| format!("{e}: {}", error_text(err)))?;
            let vs = Owned::new(send!(lib.0, "newFunctionWithName:", ns_string("vs") => Id; Id), "the vertex function")?;
            let fs = Owned::new(send!(lib.0, "newFunctionWithName:", ns_string("fs") => Id; Id), "the fragment function")?;
            let desc = Owned::new(send!(send!(class("MTLRenderPipelineDescriptor\0"), "alloc"; Id), "init"; Id), "a pipeline descriptor")?;
            send!(desc.0, "setVertexFunction:", vs.0 => Id; ());
            send!(desc.0, "setFragmentFunction:", fs.0 => Id; ());
            let ca = send!(send!(desc.0, "colorAttachments"; Id), "objectAtIndexedSubscript:", 0usize => usize; Id);
            send!(ca, "setPixelFormat:", BGRA8_UNORM => usize; ());
            send!(ca, "setBlendingEnabled:", true => bool; ());
            for s in ["setSourceRGBBlendFactor:\0", "setSourceAlphaBlendFactor:\0"] {
                let f: unsafe extern "C" fn(Id, Sel, usize) = std::mem::transmute(msg_send());
                f(ca, sel(s), BLEND_ONE);
            }
            for s in ["setDestinationRGBBlendFactor:\0", "setDestinationAlphaBlendFactor:\0"] {
                let f: unsafe extern "C" fn(Id, Sel, usize) = std::mem::transmute(msg_send());
                f(ca, sel(s), BLEND_ONE_MINUS_SOURCE_ALPHA);
            }
            let mut err = NIL;
            let pipeline = send!(device.0, "newRenderPipelineStateWithDescriptor:error:", desc.0 => Id, &mut err => *mut Id; Id);
            let pipeline = Owned::new(pipeline, "the pipeline").map_err(|e| format!("{e}: {}", error_text(err)))?;
            let dummy = Owned::new(send!(device.0, "newTextureWithDescriptor:", texture_desc(R8_UNORM, 1, 1, USAGE_SHADER_READ) => Id; Id), "a texture")?;
            Ok(Compositor {
                device,
                queue,
                pipeline,
                dummy,
                builder: Builder::default(),
                instances: None,
                atlases: [None, None],
                list: Vec::new(),
                header: None,
                spare: Vec::new(),
                skip_next: false,
                limits: Limits::default(),
            })
        }
    }

    /// Uses the atlas at `ptr`, `len` bytes, as the pane's atlas `slot`
    /// (0 or 1, as lists name them): its header is checked and each page
    /// becomes a texture over the memory itself, so glyphs written there
    /// later are drawn without an upload. The current list goes: lists
    /// are checked against the atlases bound.
    ///
    /// # Safety
    /// The memory stays mapped, readable, until another atlas is bound
    /// in that slot, [`Compositor::unbind_atlases`] or the compositor is
    /// dropped. Its contents may change at any time; only pixels drawn
    /// can be wrong.
    pub unsafe fn bind_atlas(&mut self, slot: usize, ptr: *const u8, len: usize) -> Result<AtlasShape, String> {
        if slot >= self.atlases.len() {
            return Err(format!("atlas {slot}: a pane has {}", self.atlases.len()));
        }
        self.atlases[slot] = None;
        self.header = None;
        let _pool = Pool::new();
        // SAFETY: as the caller promises, `len` bytes are readable at `ptr`
        let head = atlas::Header::read(unsafe { std::slice::from_raw_parts(ptr, len.min(64)) }, len as u64).map_err(|e| e.to_string())?;
        if !(ptr as usize).is_multiple_of(VM_PAGE) || !(head.size as usize).is_multiple_of(VM_PAGE) {
            return Err("the atlas is not page aligned".into());
        }
        // SAFETY: the buffer is made over the memory without copying and freeing nothing; the textures
        // over it start on page boundaries
        unsafe {
            let align = send!(self.device.0, "minimumLinearTextureAlignmentForPixelFormat:", R8_UNORM => usize; usize);
            if align == 0 || !(head.side as usize).is_multiple_of(align) || !atlas::PAGES_AT.is_multiple_of(align) {
                return Err(format!("pages are not aligned to the device's {align} bytes"));
            }
            let buf = send!(self.device.0, "newBufferWithBytesNoCopy:length:options:deallocator:",
                ptr.cast_mut().cast::<std::ffi::c_void>() => Id, head.size as usize => usize, STORAGE_SHARED => usize, NIL => Id; Id);
            let buffer = Owned::new(buf, "a buffer over the atlas")?;
            let side = head.side as usize;
            let mut pages = Vec::with_capacity(head.pages as usize);
            for i in 0..head.pages {
                let d = texture_desc(R8_UNORM, side, side, USAGE_SHADER_READ);
                let t = send!(buffer.0, "newTextureWithDescriptor:offset:bytesPerRow:", d => Id, head.page_at(i) => usize, side => usize; Id);
                pages.push(Owned::new(t, "an atlas page texture")?);
            }
            let shape = AtlasShape { pages: head.pages, side: head.side };
            self.atlases[slot] = Some(Atlas { pages, shape, _buffer: buffer });
            Ok(shape)
        }
    }

    pub fn unbind_atlases(&mut self) {
        self.atlases = [None, None];
        self.header = None;
    }

    /// Takes `list` as the pane's current list: copied first, then the
    /// copy checked against the atlas it names, once per commit and not
    /// per frame. A list buffer of shared memory the content process may
    /// write at any time can be passed as it is: nothing but the copy is
    /// read, and a write racing the copy only makes a list that fails the
    /// check or draws wrong. A list that fails leaves the current one in
    /// place.
    pub fn set_list(&mut self, list: &[u8]) -> Result<Header, ListError> {
        if list.len() as u64 > dlist::MAX_BYTES {
            return Err(ListError::Body);
        }
        self.spare.clear();
        self.spare.extend_from_slice(list);
        let shape = dlist::atlas_of(&self.spare).map_or(AtlasShape { pages: 0, side: 0 }, |a| self.shape(a));
        let header = check(&self.spare, shape)?;
        std::mem::swap(&mut self.list, &mut self.spare);
        // the spare keeps the old list's room only while it is near the new one's
        if self.spare.capacity() > 2 * self.list.len().max(1 << 16) {
            self.spare = Vec::new();
        }
        self.header = Some(header);
        Ok(header)
    }

    /// Lets go of what drawing needs from frame to frame, for a pane not
    /// shown; the list and the atlases stay.
    pub fn release(&mut self) {
        self.instances = None;
        self.builder.release();
        self.spare = Vec::new();
    }

    /// A target to draw into and read back: BGRA8, shared storage.
    pub fn new_target(&self, width: u32, height: u32) -> Result<Owned, String> {
        let _pool = Pool::new();
        let d = texture_desc(BGRA8_UNORM, width as usize, height as usize, USAGE_RENDER_TARGET | USAGE_SHADER_READ);
        // SAFETY: the device is live; the texture is owned once made
        Owned::new(unsafe { send!(self.device.0, "newTextureWithDescriptor:", d => Id; Id) }, "a target texture")
    }

    /// A buffer for `n` instances: made larger when they do not fit,
    /// smaller when they need a quarter of it.
    fn instance_buffer(&mut self, n: usize) -> Result<Id, String> {
        let bytes = (n * std::mem::size_of::<Instance>()).max(1 << 16);
        if self.instances.as_ref().is_none_or(|(_, cap)| *cap < bytes || *cap >= 4 * bytes) {
            let cap = bytes.next_power_of_two().min(MAX_INSTANCE_BYTES).max(bytes);
            // SAFETY: the device is live; the buffer is owned once made
            let b = unsafe { send!(self.device.0, "newBufferWithLength:options:", cap => usize, STORAGE_SHARED => usize; Id) };
            self.instances = Some((Owned::new(b, "an instance buffer")?, cap));
        }
        Ok(self.instances.as_ref().expect("made above").0.0)
    }
}

#[path = "gpu_draw.rs"]
mod draw;
pub use draw::read_back;

impl Compositor {
    /// Page `p` of atlas `atlas`, or a blank texture.
    fn page(&self, atlas: u32, p: Option<u16>) -> Id {
        let a = self.atlases.get(atlas as usize).and_then(Option::as_ref);
        p.zip(a).and_then(|(p, a)| a.pages.get(p as usize)).map_or(self.dummy.0, |t| t.0)
    }

    /// What atlas `atlas` has: nothing when it is not bound.
    fn shape(&self, atlas: u32) -> AtlasShape {
        let a = self.atlases.get(atlas as usize).and_then(Option::as_ref);
        a.map_or(AtlasShape { pages: 0, side: 0 }, |a| a.shape)
    }

    fn premul_canvas(h: &Header) -> MTLClearColor {
        let [r, g, b, a] = premul(h.canvas).map(f64::from);
        MTLClearColor { red: r, green: g, blue: b, alpha: a }
    }

    fn view_ok(target: Id, view: View) -> Result<(), DrawError> {
        // SAFETY: the caller of `draw` promises a live texture
        let (w, h, f) = unsafe { (send!(target, "width"; usize), send!(target, "height"; usize), send!(target, "pixelFormat"; usize)) };
        if f != BGRA8_UNORM {
            return Err(DrawError::Target(format!("pixel format {f}, not BGRA8")));
        }
        match (w, h) == (view.width as usize, view.height as usize) {
            true => Ok(()),
            false => Err(DrawError::Target(format!("{w}x{h}, not the view's {}x{}", view.width, view.height))),
        }
    }
}
