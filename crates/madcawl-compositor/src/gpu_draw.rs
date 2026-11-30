//! Drawing one frame, and reading a target back.

use std::time::Duration;

use super::{Compositor, DrawError, Stats};
use crate::instances::{Instance, View};
use crate::objc::*;

impl Compositor {
    /// Draws the current list for `view` into `target`, the whole of it:
    /// cleared to the list's canvas color, then every instance in paint
    /// order, under the limits. It returns once the GPU is done, which
    /// the cover cap keeps short. When the frame before was cut or over
    /// budget it draws nothing and says so, every other frame.
    ///
    /// # Safety
    /// `target` is a live `MTLTexture` of this compositor's device, BGRA8
    /// with render target usage, the view's size.
    pub unsafe fn draw(&mut self, view: View, target: Id) -> Result<Stats, DrawError> {
        let _pool = Pool::new();
        let header = self.header.ok_or(DrawError::NoList)?;
        Compositor::view_ok(target, view)?;
        if std::mem::take(&mut self.skip_next) {
            let none = Stats { header, instances: 0, batches: 0, cut: false, cover: 0.0, gpu: Duration::ZERO, over_budget: false, skipped: true };
            return Ok(none);
        }
        let mut builder = std::mem::take(&mut self.builder);
        builder.set_max(self.limits.max_instances.min(crate::instances::MAX_INSTANCES));
        builder.set_max_cover(self.limits.max_cover);
        let b = builder.instances_of(&self.list, &header, view);
        // SAFETY: as the caller promises
        let gpu = unsafe { self.encode(&builder, header.atlas, Compositor::premul_canvas(&header), view, target) };
        let batches = builder.batches.len();
        self.builder = builder;
        let gpu = gpu?;
        let over_budget = gpu > self.limits.budget;
        self.skip_next = over_budget || b.cut;
        Ok(Stats { header, instances: b.instances, batches, cut: b.cut, cover: b.cover, gpu, over_budget, skipped: false })
    }

    // SAFETY: `target` is a live BGRA8 render target of the view's size
    unsafe fn encode(&mut self, b: &crate::instances::Builder, atlas: u32, clear: MTLClearColor, view: View, target: Id) -> Result<Duration, DrawError> {
        let n = b.instances.len();
        let buf = self.instance_buffer(n).map_err(DrawError::Gpu)?;
        // SAFETY: the buffer holds at least `n` instances and the GPU is not reading it: every frame
        // waits for its command buffer before returning
        unsafe {
            let dst = send!(buf, "contents"; *mut std::ffi::c_void).cast::<Instance>();
            std::ptr::copy_nonoverlapping(b.instances.as_ptr(), dst, n);
            let cmd = send!(self.queue.0, "commandBuffer"; Id);
            let rpd = send!(class("MTLRenderPassDescriptor\0"), "renderPassDescriptor"; Id);
            let ca = send!(send!(rpd, "colorAttachments"; Id), "objectAtIndexedSubscript:", 0usize => usize; Id);
            send!(ca, "setTexture:", target => Id; ());
            send!(ca, "setLoadAction:", LOAD_CLEAR => usize; ());
            send!(ca, "setStoreAction:", STORE_STORE => usize; ());
            send!(ca, "setClearColor:", clear => MTLClearColor; ());
            let enc = send!(cmd, "renderCommandEncoderWithDescriptor:", rpd => Id; Id);
            if n > 0 {
                let size = [view.width as f32, view.height as f32];
                send!(enc, "setRenderPipelineState:", self.pipeline.0 => Id; ());
                send!(enc, "setVertexBuffer:offset:atIndex:", buf => Id, 0usize => usize, 0usize => usize; ());
                send!(enc, "setFragmentBuffer:offset:atIndex:", buf => Id, 0usize => usize, 0usize => usize; ());
                send!(enc, "setVertexBytes:length:atIndex:", size.as_ptr().cast::<std::ffi::c_void>() => *const std::ffi::c_void, 8usize => usize, 1usize => usize; ());
                for batch in &b.batches {
                    send!(enc, "setFragmentTexture:atIndex:", self.page(atlas, batch.page) => Id, 0usize => usize; ());
                    send!(enc, "drawPrimitives:vertexStart:vertexCount:instanceCount:baseInstance:",
                        PRIMITIVE_TRIANGLE => usize, 0usize => usize, 6usize => usize, batch.count as usize => usize, batch.start as usize => usize; ());
                }
            }
            send!(enc, "endEncoding"; ());
            send!(cmd, "commit"; ());
            send!(cmd, "waitUntilCompleted"; ());
            if send!(cmd, "status"; usize) == COMMAND_BUFFER_ERROR {
                return Err(DrawError::Gpu(error_text(send!(cmd, "error"; Id))));
            }
            let secs = send!(cmd, "GPUEndTime"; f64) - send!(cmd, "GPUStartTime"; f64);
            Ok(Duration::from_secs_f64(secs.max(0.0)))
        }
    }
}

/// The pixels of `target`, premultiplied BGRA, top row first, rows
/// `width * 4` bytes.
///
/// # Safety
/// `target` is a live BGRA8 `MTLTexture` with shared storage, `width` by
/// `height`, that no command buffer is drawing into.
pub unsafe fn read_back(target: Id, width: u32, height: u32) -> Vec<u8> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w * h * 4];
    let region = MTLRegion { origin: MTLOrigin::default(), size: MTLSize { width: w, height: h, depth: 1 } };
    // SAFETY: as the caller promises; `out` holds the whole region
    unsafe {
        send!(target, "getBytes:bytesPerRow:fromRegion:mipmapLevel:",
            out.as_mut_ptr().cast::<std::ffi::c_void>() => *mut std::ffi::c_void, w * 4 => usize, region => MTLRegion, 0usize => usize; ());
    }
    out
}
