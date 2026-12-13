//! Native desktop-owned premultiplied window surfaces. Applications never receive
//! either the presentation buffer or the physical framebuffer pointer.
use super::{DisplayDevice, PresentRegion};
const PIXELS: usize = 2560 * 1600;
const SCRATCH_PIXELS: usize = 3840 * 2160;
// Six ordinary shell slots plus one persistent surface per navigator instance.
const SLOTS: usize = 13;
static mut DIRECT_PAINT: bool = false;
// ui_scale is bounded to 1 or 2, and saved radii to 40 logical pixels.
// Only corner tiles are retained; no full-screen allocation on each repaint.
static mut CORNER_BACKDROP: [u32; 4*80*80] = [0; 4*80*80];
static mut CORNER_MASK_BUSY: bool = false;

static BUSY_NS:[core::sync::atomic::AtomicU64;SLOTS]=[const {core::sync::atomic::AtomicU64::new(0)};SLOTS];
// ------------------------=
// FUNC: surface_busy_ns
// DESC: Reads the accumulated compositor work for one retained window slot.
// ------------------=
pub(crate) fn surface_busy_ns(slot:usize)->u64 {
    BUSY_NS.get(slot).map(|n|n.load(core::sync::atomic::Ordering::Relaxed)).unwrap_or(0)
}

struct DirectPaint { previous: bool }
impl DirectPaint {
    // ------------------------=
    // FUNC: enter
    // DESC: Marks the serialized UI painter as uncached without changing framebuffer alpha semantics.
    // ------------------=
    fn enter() -> Self {
        unsafe { Self { previous: core::mem::replace(&mut *(&raw mut DIRECT_PAINT),true) } }
    }
}
impl Drop for DirectPaint {
    // ------------------------=
    // FUNC: drop
    // DESC: Restores nested direct-paint state on normal return and host-test panic unwinding.
    // ------------------=
    fn drop(&mut self) { unsafe { DIRECT_PAINT=self.previous; } }
}

// ------------------------=
// FUNC: application_paint_active
// DESC: Prevents application cache-entry recursion when large surfaces must paint directly instead of recording retained pixels.
// ------------------=
pub(super) fn application_paint_active(recording: bool) -> bool {
    recording || unsafe { DIRECT_PAINT }
}

// ------------------------=
// FUNC: invalidate_revision
// DESC: Invalidates only the visible owner's cached window when its committed projection changes; unchanged or hidden observations do not repaint.
// ------------------=
pub(super) fn invalidate_revision(
    slot: usize,
    previous: &mut Option<u64>,
    current: Option<u64>,
) -> bool {
    if *previous == current {
        return false;
    }
    *previous = current;
    if current.is_none() || slot >= SLOTS {
        return false;
    }
    unsafe {
        let cache = &mut (*(&raw mut WINDOWS))[slot];
        cache.valid = false;
        cache.damage = None;
    }
    true
}

#[derive(Clone, Copy)]
struct CachedWindow {
    valid: bool,
    has_pixels: bool,
    icon_theme: u8,
    width: usize,
    height: usize,
    inset: (usize, usize),
    damage: Option<PresentRegion>,
    pixels: [u32; PIXELS],
}
static mut WINDOWS: [CachedWindow; SLOTS] = [CachedWindow {
    valid: false,
    has_pixels: false,
    // Invalid entries never consult their theme. Keep the initializer zero so
    // the bounded pixel cache occupies BSS, not bytes in the installed kernel.
    icon_theme: 0,
    width: 0,
    height: 0,
    inset: (0, 0),
    damage: None,
    pixels: [0; PIXELS],
}; SLOTS];
static mut SCRATCH: [u32; SCRATCH_PIXELS] = [0; SCRATCH_PIXELS];

// ------------------------=
// FUNC: surface_bytes
// DESC: Reports the backing pixels occupied by one shell application, excluding shared scratch space.
// ------------------=
pub(crate) fn surface_bytes(slot:usize)->u64 {
    unsafe{(&*(&raw const WINDOWS)).get(slot).filter(|w|w.has_pixels).map(|w|(w.width*w.height*4)as u64).unwrap_or(0)}
}

// ------------------------=
// FUNC: invalidate
// DESC: Invalidates native surfaces after content or appearance changes, not translations.
// ------------------=
pub(super) fn invalidate() {
    unsafe {
        let windows = &mut *(&raw mut WINDOWS);
        for window in windows {
            window.valid = false;
            window.damage = None;
        }
    }
}

// ------------------------=
// FUNC: invalidate_content
// DESC: Invalidates application pixels only when their content changes, excluding the independent desktop chat revision mixed into scene content.
// ------------------=
pub(super) fn invalidate_content(previous: u32, previous_chat: u64, current: u32, chat: u64) -> bool {
    let previous_application = previous ^ (previous_chat as u32 ^ (previous_chat >> 32) as u32);
    let application = current ^ (chat as u32 ^ (chat >> 32) as u32);
    if previous_application == application {
        return false;
    }
    invalidate();
    true
}

// ------------------------=
// FUNC: invalidate_region
// DESC: Invalidates a bounded region of one unchanged window surface without discarding unrelated cached windows.
// ------------------=
pub(super) fn invalidate_region(slot: usize, region: PresentRegion) {
    if slot >= SLOTS || region.left >= region.right || region.top >= region.bottom {
        return;
    }
    unsafe {
        let cache = &mut (*(&raw mut WINDOWS))[slot];
        if !cache.valid {
            return;
        }
        cache.damage = Some(match cache.damage {
            Some(previous) => PresentRegion {
                left: previous.left.min(region.left),
                top: previous.top.min(region.top),
                right: previous.right.max(region.right),
                bottom: previous.bottom.max(region.bottom),
            },
            None => region,
        });
    }
}

// ------------------------=
// FUNC: over
// DESC: Composes a cached premultiplied pixel over an opaque destination in either channel order.
// ------------------=
pub(super) fn over(source: u32, destination: u32) -> u32 {
    let inverse = 255 - (source >> 24);
    let channel = |shift: u32| {
        (((source >> shift) & 255u32) + ((destination >> shift) & 255) * inverse / 255).min(255)
    };
    channel(0) | channel(8) << 8 | channel(16) << 16
}

// ------------------------=
// FUNC: mix_channels
// DESC: Interpolates pairs of independent eight-bit premultiplied channels in parallel.
// ------------------=
#[inline]
fn mix_channels(a: u32, b: u32, fraction: u32) -> u32 {
    const PAIRS: u32 = 0x00ff00ff;
    let mix = |x, y| (((x & PAIRS) * (256 - fraction) + (y & PAIRS) * fraction) >> 8) & PAIRS;
    mix(a, b) | (mix(a >> 8, b >> 8) << 8)
}

impl DisplayDevice {
    // ------------------------=
    // FUNC: window_buffer_in_ram
    // DESC: Allows bulk stores only to a software framebuffer, preserving volatile device writes.
    // ------------------=
    fn window_buffer_in_ram(&self) -> bool {
        #[cfg(target_os = "none")]
        { self.back_buffered }
        #[cfg(not(target_os = "none"))]
        { true }
    }

    // ------------------------=
    // FUNC: retained_application_window
    // DESC: Presents an application surface and reapplies OS-owned chrome on every full, cached, clipped and fallback repaint.
    // ------------------=
    pub(super) fn retained_application_window(
        &mut self,
        slot: usize,
        bounds: (i32, i32, usize, usize),
        active: bool,
        paint: impl FnOnce(&mut Self),
    ) {
        #[cfg(target_os="none")]
        let before=crate::ui::performance::monotonic_ns();
        let style=crate::ui::panel_recipe::surface_style(crate::ui::panel_recipe::Surface::Frame);
        let radius=if style.corners==2 && !self.recording_surface && !unsafe {CORNER_MASK_BUSY} {
            (usize::from(style.radius)*self.ui_scale()).min(80).min(bounds.2/2).min(bounds.3/2)
        }else{0};
        if radius>0 { unsafe {CORNER_MASK_BUSY=true;} self.window_corner_backdrop(bounds,radius,false); }
        self.retained_window_at(slot, bounds, |target| {
            let previous=target.render_clip;
            // A retained surface is painted at a recoverable nonnegative source
            // origin; signed translation/cropping is applied during composition.
            let x=if target.recording_surface {bounds.0.max(0)}else{bounds.0};
            let y=if target.recording_surface {bounds.1.max(0)}else{bounds.1};
            let right=(i64::from(x)+bounds.2 as i64).clamp(0,target.width as i64) as usize;
            let bottom=(i64::from(y)+bounds.3 as i64).clamp(0,target.height as i64) as usize;
            let left=x.max(0) as usize;let top=y.max(0) as usize;
            target.intersect_render_clip(left,top,right.saturating_sub(left),bottom.saturating_sub(top));
            paint(target);
            target.render_clip=previous;
        });
        if radius>0 { self.window_corner_backdrop(bounds,radius,true); unsafe {CORNER_MASK_BUSY=false;} }
        self.precision_window_frame_opacity(
            crate::ui::geometry::Rect { x: bounds.0, y: bounds.1,
                width: bounds.2 as u32, height: bounds.3 as u32 },
            active, self.ui_scale(), crate::ui::desktop_effects::opacity());
        #[cfg(target_os="none")]
        if let (Some(start),Some(end),Some(counter))=(before,crate::ui::performance::monotonic_ns(),BUSY_NS.get(slot)){
            counter.fetch_add(end.saturating_sub(start),core::sync::atomic::Ordering::Relaxed);
        }
    }

    // ------------------------=
    // FUNC: window_corner_backdrop
    // DESC: Clips the entire composited application against its original backdrop, including cached, blurred and direct fallback content.
    // ------------------=
    pub(super) fn window_corner_backdrop(&mut self,bounds:(i32,i32,usize,usize),r:usize,restore:bool) {
        for corner in 0..4 {for cy in 0..r {for cx in 0..r {
            let x=if corner&1==0 {cx}else{bounds.2-r+cx};
            let y=if corner&2==0 {cy}else{bounds.3-r+cy};
            let sx=i64::from(bounds.0)+x as i64;let sy=i64::from(bounds.1)+y as i64;
            if sx<0 || sy<0 || sx>=self.width as i64 || sy>=self.height as i64 {continue;}
            let sx=sx as usize;let sy=sy as usize;
            if self.clipped_render_region(sx,sy,1,1).is_none(){continue;}
            let at=corner*r*r+cy*r+cx;
            unsafe {
                let pixel=self.buffer.add(sy*self.stride+sx);
                if !restore {(*(&raw mut CORNER_BACKDROP))[at]=core::ptr::read_volatile(pixel);continue;}
                let coverage=u32::from(crate::ui::panel_recipe::rounded_shape(x,y,bounds.2,bounds.3,r).0);
                if coverage==255 {continue;}
                let before=(*(&raw const CORNER_BACKDROP))[at];let now=core::ptr::read_volatile(pixel);
                let c=|shift:u32| ((((now>>shift)&255)*coverage+((before>>shift)&255)*(255-coverage)+127)/255)<<shift;
                core::ptr::write_volatile(pixel,c(0)|c(8)|c(16));
            }
        }}}
    }

    // ------------------------=
    // FUNC: spatial_surface
    // DESC: Bilinearly scales a premultiplied retained surface into a clipped destination without application paint work.
    // ------------------=
    pub(super) fn spatial_surface(
        &mut self,
        pixels: &[u32],
        width: usize,
        height: usize,
        bounds: (usize, usize, usize, usize),
    ) {
        let (left, top, w, h) = bounds;
        if width == 0
            || height == 0
            || w == 0
            || h == 0
            || width.checked_mul(height).is_none_or(|n| n > pixels.len())
        {
            return;
        }
        let Some(region) = self.clipped_render_region(left, top, w, h) else {
            return;
        };
        for y in region.top..region.bottom {
            let sy = ((y - top) * 256 * height / h).min((height - 1) * 256);
            for x in region.left..region.right {
                let sx = ((x - left) * 256 * width / w).min((width - 1) * 256);
                let x0 = sx >> 8;
                let y0 = sy >> 8;
                let mut pixel = pixels[y0 * width + x0];
                if sx & 255 != 0 || sy & 255 != 0 {
                    let right = (x0 + 1).min(width - 1);
                    let lower = (y0 + 1).min(height - 1) * width;
                    let top = mix_channels(pixel, pixels[y0 * width + right], (sx & 255) as u32);
                    let bottom = mix_channels(pixels[lower + x0], pixels[lower + right], (sx & 255) as u32);
                    pixel = mix_channels(top, bottom, (sy & 255) as u32);
                }
                if pixel >> 24 == 0 { continue; }
                unsafe {
                    let out = self.buffer.add(y * self.stride + x);
                    let alpha = if self.recording_surface {
                        ((pixel >> 24) + (*out >> 24) * (255 - (pixel >> 24)) / 255) << 24
                    } else {
                        0
                    };
                    *out = over(pixel, *out) | alpha;
                }
            }
        }
        self.mark_dirty_rect(
            region.left,
            region.top,
            region.right - region.left,
            region.bottom - region.top,
        );
    }
    // ------------------------=
    // FUNC: spatial_preview
    // DESC: Samples a real retained window with bilinear premultiplied filtering without calling its renderer.
    // ------------------=
    pub(super) fn spatial_preview(&mut self, slot: usize, bounds: (usize, usize, usize, usize)) -> bool {
        if slot >= SLOTS {
            return false;
        }
        let (left, top, width, height) = bounds;
        if width == 0 || height == 0 {
            return false;
        }
        unsafe {
            let cache = &(*(&raw const WINDOWS))[slot];
            if !cache.has_pixels || cache.width == 0 || cache.height == 0 {
                return false;
            }
            // Preserve aspect ratio; no stretched fonts in overview thumbnails.
            let factor = (width * 65536 / cache.width).min(height * 65536 / cache.height);
            let w = (cache.width * factor / 65536).max(1);
            let h = (cache.height * factor / 65536).max(1);
            let left = left + (width - w) / 2;
            let top = top + (height - h) / 2;
            self.spatial_surface(&cache.pixels, cache.width, cache.height, (left, top, w, h));
        }
        true
    }
    // ------------------------=
    // FUNC: retained_window
    // DESC: Rasterizes a changed window once into a private surface, then clips and composites cached pixels.
    // ------------------=
    pub(super) fn retained_window(
        &mut self,
        slot: usize,
        bounds: (usize, usize, usize, usize),
        paint: impl FnOnce(&mut Self),
    ) {
        self.retained_window_at(slot,(bounds.0 as i32,bounds.1 as i32,bounds.2,bounds.3),paint);
    }

    // ------------------------=
    // FUNC: retained_window_at
    // DESC: Crops a retained surface at a signed screen origin without reflowing its contents at the left edge.
    // ------------------=
    pub(super) fn retained_window_at(
        &mut self,
        slot: usize,
        signed_bounds: (i32,i32,usize,usize),
        paint: impl FnOnce(&mut Self),
    ) {
        let crop_x=signed_bounds.0.saturating_neg().max(0) as usize;
        let crop_y=signed_bounds.1.saturating_neg().max(0) as usize;
        let bounds=(signed_bounds.0.max(0) as usize,signed_bounds.1.max(0) as usize,signed_bounds.2,signed_bounds.3);
        if self.recording_surface || slot >= SLOTS || self.stride * self.height > SCRATCH_PIXELS {
            let _direct=DirectPaint::enter();
            paint(self);
            return;
        }
        let (left, top, width, height) = bounds;
        let padding = 16 * self.ui_scale();
        let inset = (left.min(padding), top.min(padding));
        let left = left.saturating_sub(padding);
        let top = top.saturating_sub(padding);
        let width = width
            .saturating_add(padding * 2)
            .min(self.width.saturating_sub(left));
        let height = height
            .saturating_add(padding * 2)
            .min(self.height.saturating_sub(top));
        if width == 0 || height == 0 {
            return;
        }
        if width.saturating_mul(height) > PIXELS {
            let _direct=DirectPaint::enter();
            paint(self);
            return;
        }
        let Some(region) = self.clipped_render_region(left, top, width.saturating_sub(crop_x), height.saturating_sub(crop_y)) else {
            return;
        };
        let icon_theme = self.active_icon_theme();
        unsafe {
            let cache = &mut (*(&raw mut WINDOWS))[slot];
            let rebuild = !cache.valid
                || cache.icon_theme != icon_theme
                || cache.width != width
                || cache.height != height
                || cache.inset != inset;
            if rebuild || cache.damage.is_some() {
                let changed = if rebuild || crop_x!=0 || crop_y!=0 {
                    PresentRegion {
                        left,
                        top,
                        right: left + width,
                        bottom: top + height,
                    }
                } else {
                    let damage = cache.damage.unwrap();
                    PresentRegion {
                        left: damage.left.clamp(left, left + width),
                        top: damage.top.clamp(top, top + height),
                        right: damage.right.clamp(left, left + width),
                        bottom: damage.bottom.clamp(top, top + height),
                    }
                };
                let scratch = (&raw mut SCRATCH).cast::<u32>();
                for y in changed.top..changed.bottom {
                    core::ptr::write_bytes(
                        scratch.add(y * self.stride + changed.left),
                        0,
                        changed.right.saturating_sub(changed.left),
                    );
                }
                let mut target = *self;
                target.buffer = scratch;
                target.recording_surface = true;
                target.fast_motion_frame = true;
                target.render_clip = Some(changed);
                paint(&mut target);
                for y in changed.top..changed.bottom {
                    core::ptr::copy_nonoverlapping(
                        scratch.add(y * self.stride + changed.left),
                        cache
                            .pixels
                            .as_mut_ptr()
                            .add((y - top) * width + changed.left.saturating_sub(left)),
                        changed.right.saturating_sub(changed.left),
                    );
                }
                cache.width = width;
                cache.height = height;
                cache.inset = inset;
                cache.valid = true;
                cache.has_pixels = true;
                cache.icon_theme = icon_theme;
                cache.damage = None;
            }
            let effect_opacity=crate::ui::desktop_effects::opacity();
            let (opacity, blur) = self.active_background_effects();
            if effect_opacity==255 && slot != 5 && blur >= 2 && opacity < 100 && !self.fast_motion_frame {
                self.blur_framebuffer_region(bounds.0, bounds.1, bounds.2.saturating_sub(crop_x), bounds.3.saturating_sub(crop_y), blur as usize);
            }
            for y in region.top..region.bottom {
                if y & 31 == 0 {
                    crate::ui::input_capture::poll();
                }
                let mut x = region.left;
                while x < region.right {
                    let offset = (y - top + crop_y) * width + x - left + crop_x;
                    // Most app content is opaque. Let the compiler vectorize
                    // whole spans without a destination read or alpha branch.
                    if self.window_buffer_in_ram() && effect_opacity == 255 && x + 16 <= region.right {
                        let span = &cache.pixels[offset..offset+16];
                        if span.iter().fold(u32::MAX, |a, &p| a & p) >> 24 == 255 {
                            let dst = core::slice::from_raw_parts_mut(self.buffer.add(y*self.stride+x),16);
                            for (out, &pixel) in dst.iter_mut().zip(span) { *out = pixel & 0xffffff; }
                            x += 16;
                            continue;
                        }
                    }
                    let dest_x = x;
                    x += 1;
                    let source = cache.pixels[offset];
                    let source=if effect_opacity==255 {source} else {
                        crate::ui::desktop_effects::fade_pixel(source,effect_opacity)
                    };
                    if source >> 24 == 0 {
                        continue;
                    }
                    let destination = self.buffer.add(y * self.stride + dest_x);
                    let pixel = if source >> 24 == 255 {
                        source & 0xffffff
                    } else {
                        over(source, core::ptr::read_volatile(destination))
                    };
                    core::ptr::write_volatile(destination, pixel);
                }
            }
        }
        self.mark_dirty_rect(
            region.left,
            region.top,
            region.right - region.left,
            region.bottom - region.top,
        );
    }
}
