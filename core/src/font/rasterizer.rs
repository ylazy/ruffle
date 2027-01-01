use crate::font::{Font, FontAtlasGlyph, FontAtlases};
use fnv::FnvHashMap;
use ruffle_render::bitmap::{Bitmap, BitmapFormat};
use ruffle_render::shape_utils::{DistilledShape, DrawCommand, DrawPath};
use swf::Twips;

const FLATTEN_TOLERANCE_PX: f32 = 0.05;
const MAX_SUBDIV_DEPTH: u8 = 8;
const MAX_GLYPH_DIM_PX: u32 = 512;
const MAX_CACHE_ENTRIES: usize = 8192;
const MAX_SCALER_ENTRIES: usize = 64;

type RasterizeResult = Result<Option<(Bitmap<'static>, i32, i32)>, ()>;

/// A directed flattened line segment in Y-down pixel space relative to baseline `(0, 0)`.
#[derive(Copy, Clone, Debug)]
struct Segment {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

/// 256-level analytical signed-area scanline rasterizer (NonZero winding rule).
///
/// Outputs premultiplied white RGBA (`[a, a, a, a]`) matching Ruffle's `bitmap.wgsl`
/// and `bitmap.frag` color-transform tinting pipeline.
pub struct AnalyticalRasterizer {
    segments: Vec<Segment>,
    cur_x: f32,
    cur_y: f32,
    start_x: f32,
    start_y: f32,
    has_point: bool,
}

impl AnalyticalRasterizer {
    #[cfg(test)]
    pub fn new() -> Self {
        Self::with_segments(Vec::new())
    }

    fn with_segments(mut segments: Vec<Segment>) -> Self {
        segments.clear();
        Self {
            segments,
            cur_x: 0.0,
            cur_y: 0.0,
            start_x: 0.0,
            start_y: 0.0,
            has_point: false,
        }
    }

    #[inline]
    pub fn move_to(&mut self, x: f32, y: f32) {
        if self.has_point {
            self.close();
        }
        self.cur_x = x;
        self.cur_y = y;
        self.start_x = x;
        self.start_y = y;
        self.has_point = true;
    }

    #[inline]
    pub fn line_to(&mut self, x: f32, y: f32) {
        if !self.has_point {
            self.move_to(x, y);
            return;
        }
        let x0 = self.cur_x;
        let y0 = self.cur_y;
        self.cur_x = x;
        self.cur_y = y;
        if (y - y0).abs() >= 1e-6 || (x - x0).abs() >= 1e-6 {
            self.segments.push(Segment {
                x0,
                y0,
                x1: x,
                y1: y,
            });
        }
    }

    #[inline]
    pub fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        if !self.has_point {
            self.move_to(x, y);
            return;
        }
        let x0 = self.cur_x;
        let y0 = self.cur_y;
        self.flatten_quad([x0, y0], [cx, cy], [x, y], 0);
        self.cur_x = x;
        self.cur_y = y;
    }

    #[inline]
    pub fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        if !self.has_point {
            self.move_to(x, y);
            return;
        }
        let x0 = self.cur_x;
        let y0 = self.cur_y;
        self.flatten_cubic([x0, y0], [cx0, cy0], [cx1, cy1], [x, y], 0);
        self.cur_x = x;
        self.cur_y = y;
    }

    #[inline]
    pub fn close(&mut self) {
        if self.has_point {
            let x0 = self.cur_x;
            let y0 = self.cur_y;
            let x1 = self.start_x;
            let y1 = self.start_y;
            if (y1 - y0).abs() >= 1e-6 || (x1 - x0).abs() >= 1e-6 {
                self.segments.push(Segment { x0, y0, x1, y1 });
            }
            self.cur_x = x1;
            self.cur_y = y1;
            self.has_point = false;
        }
    }

    fn flatten_quad(&mut self, p0: [f32; 2], c: [f32; 2], p1: [f32; 2], depth: u8) {
        let err = (p0[0] - 2.0 * c[0] + p1[0]).hypot(p0[1] - 2.0 * c[1] + p1[1]) * 0.25;
        if depth >= MAX_SUBDIV_DEPTH || err <= FLATTEN_TOLERANCE_PX {
            if (p1[1] - p0[1]).abs() >= 1e-6 || (p1[0] - p0[0]).abs() >= 1e-6 {
                self.segments.push(Segment {
                    x0: p0[0],
                    y0: p0[1],
                    x1: p1[0],
                    y1: p1[1],
                });
            }
            return;
        }
        let m0 = [0.5 * (p0[0] + c[0]), 0.5 * (p0[1] + c[1])];
        let m1 = [0.5 * (c[0] + p1[0]), 0.5 * (c[1] + p1[1])];
        let m = [0.5 * (m0[0] + m1[0]), 0.5 * (m0[1] + m1[1])];
        self.flatten_quad(p0, m0, m, depth + 1);
        self.flatten_quad(m, m1, p1, depth + 1);
    }

    fn flatten_cubic(&mut self, p0: [f32; 2], c0: [f32; 2], c1: [f32; 2], p1: [f32; 2], depth: u8) {
        let d0 = (3.0 * c0[0] - 2.0 * p0[0] - p1[0]).hypot(3.0 * c0[1] - 2.0 * p0[1] - p1[1]);
        let d1 = (3.0 * c1[0] - p0[0] - 2.0 * p1[0]).hypot(3.0 * c1[1] - p0[1] - 2.0 * p1[1]);
        let err = d0.max(d1) * 0.25;
        if depth >= MAX_SUBDIV_DEPTH || err <= FLATTEN_TOLERANCE_PX {
            if (p1[1] - p0[1]).abs() >= 1e-6 || (p1[0] - p0[0]).abs() >= 1e-6 {
                self.segments.push(Segment {
                    x0: p0[0],
                    y0: p0[1],
                    x1: p1[0],
                    y1: p1[1],
                });
            }
            return;
        }
        let p01 = [0.5 * (p0[0] + c0[0]), 0.5 * (p0[1] + c0[1])];
        let p12 = [0.5 * (c0[0] + c1[0]), 0.5 * (c0[1] + c1[1])];
        let p23 = [0.5 * (c1[0] + p1[0]), 0.5 * (c1[1] + p1[1])];
        let p012 = [0.5 * (p01[0] + p12[0]), 0.5 * (p01[1] + p12[1])];
        let p123 = [0.5 * (p12[0] + p23[0]), 0.5 * (p12[1] + p23[1])];
        let m = [0.5 * (p012[0] + p123[0]), 0.5 * (p012[1] + p123[1])];
        self.flatten_cubic(p0, p01, p012, m, depth + 1);
        self.flatten_cubic(m, p123, p23, p1, depth + 1);
    }

    /// Returns `Ok(None)` when the glyph has no visible ink (empty/whitespace),
    /// `Err(())` when bounds exceed safety limits or contain non-finite coordinates,
    /// or `Ok(Some((bitmap, offset_x, offset_y)))` with premultiplied white RGBA coverage.
    #[cfg(test)]
    pub fn finish(self, thickness: f32) -> RasterizeResult {
        let mut coverage = Vec::new();
        let (result, _) = self.finish_reusing(thickness, &mut coverage);
        result
    }

    fn finish_reusing(
        mut self,
        thickness: f32,
        buf: &mut Vec<f32>,
    ) -> (RasterizeResult, Vec<Segment>) {
        self.close();
        if self.segments.is_empty() {
            return (Ok(None), self.segments);
        }

        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;

        for seg in &self.segments {
            if !seg.x0.is_finite()
                || !seg.y0.is_finite()
                || !seg.x1.is_finite()
                || !seg.y1.is_finite()
            {
                return (Err(()), self.segments);
            }
            min_x = min_x.min(seg.x0).min(seg.x1);
            min_y = min_y.min(seg.y0).min(seg.y1);
            max_x = max_x.max(seg.x0).max(seg.x1);
            max_y = max_y.max(seg.y0).max(seg.y1);
        }

        if min_x >= max_x || min_y >= max_y {
            return (Ok(None), self.segments);
        }

        let x0 = min_x.floor() as i32;
        let y0 = min_y.floor() as i32;
        let x1 = max_x.ceil() as i32;
        let y1 = max_y.ceil() as i32;

        let width = (x1 - x0) as u32;
        let height = (y1 - y0) as u32;
        if width == 0 || height == 0 {
            return (Ok(None), self.segments);
        }
        if width > MAX_GLYPH_DIM_PX || height > MAX_GLYPH_DIM_PX {
            return (Err(()), self.segments);
        }

        let width_f = width as f32;
        let stride = width as usize + 1;
        let buf_len = stride * height as usize;
        buf.clear();
        buf.resize(buf_len, 0.0_f32);
        let ox = x0 as f32;
        let oy = y0 as f32;

        for seg in &self.segments {
            let sx0 = seg.x0 - ox;
            let sy0 = seg.y0 - oy;
            let sx1 = seg.x1 - ox;
            let sy1 = seg.y1 - oy;

            let dy_total = sy1 - sy0;
            if dy_total.abs() < 1e-6 {
                continue;
            }

            let (dir, px0, py0, px1, py1) = if dy_total > 0.0 {
                (1.0_f32, sx0, sy0, sx1, sy1)
            } else {
                (-1.0_f32, sx1, sy1, sx0, sy0)
            };

            let inv_dy = 1.0 / (py1 - py0);
            let dx_dy = (px1 - px0) * inv_dy;

            let row_start = (py0.floor() as i32).max(0);
            let row_end = (py1.ceil() as i32 - 1).min(height as i32 - 1);

            for row in row_start..=row_end {
                let ya = py0.max(row as f32);
                let yb = py1.min((row + 1) as f32);
                let row_dy = yb - ya;
                if row_dy <= 0.0 {
                    continue;
                }

                let xa = px0 + (ya - py0) * dx_dy;
                let xb = px0 + (yb - py0) * dx_dy;
                let (x_min, x_max) = if xa <= xb { (xa, xb) } else { (xb, xa) };
                let row_offset = row as usize * stride;

                if x_max <= 0.0 {
                    buf[row_offset] += row_dy * dir;
                    continue;
                }
                if x_min >= width_f {
                    continue;
                }

                let x_span = x_max - x_min;
                if x_span < 1e-6 {
                    let col = (xa.floor() as i32).clamp(0, width as i32 - 1);
                    let frac = (xa - col as f32).clamp(0.0, 1.0);
                    let h = row_dy * dir;
                    let area = h * (1.0 - frac);
                    buf[row_offset + col as usize] += area;
                    buf[row_offset + col as usize + 1] += h - area;
                    continue;
                }

                if x_min < 0.0 {
                    let left_frac = (0.0 - x_min) / x_span;
                    buf[row_offset] += row_dy * left_frac * dir;
                }

                let col_start = x_min.max(0.0).floor() as i32;
                let col_end = (x_max.min(width_f).ceil() as i32 - 1)
                    .max(col_start)
                    .min(width as i32 - 1);

                for col in col_start..=col_end {
                    let cx0 = x_min.max(col as f32);
                    let cx1 = x_max.min((col + 1) as f32);
                    if cx1 <= cx0 {
                        continue;
                    }
                    let h = row_dy * ((cx1 - cx0) / x_span) * dir;
                    let mid_x = (0.5 * ((cx0 - col as f32) + (cx1 - col as f32))).clamp(0.0, 1.0);
                    let area = h * (1.0 - mid_x);
                    buf[row_offset + col as usize] += area;
                    buf[row_offset + col as usize + 1] += h - area;
                }
            }
        }

        let apply_gamma = thickness.abs() > 1e-3;
        let gamma = if apply_gamma {
            (1.0 - thickness / 400.0).clamp(0.5, 1.8)
        } else {
            1.0
        };

        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let mut any_ink = false;
        for row in 0..height as usize {
            let row_offset = row * stride;
            let px_row = row * width as usize * 4;
            let mut acc = 0.0_f32;
            for col in 0..width as usize {
                acc += buf[row_offset + col];
                let mut cov = acc.abs().clamp(0.0, 1.0);
                if apply_gamma && cov > 0.0 && cov < 1.0 {
                    cov = cov.powf(gamma);
                }
                let a = (cov * 255.0 + 0.5) as u8;
                if a != 0 {
                    any_ink = true;
                }
                let idx = px_row + col * 4;
                pixels[idx] = a;
                pixels[idx + 1] = a;
                pixels[idx + 2] = a;
                pixels[idx + 3] = a;
            }
        }

        if !any_ink {
            return (Ok(None), self.segments);
        }

        (
            Ok(Some((
                Bitmap::new(width, height, BitmapFormat::Rgba, pixels),
                x0,
                y0,
            ))),
            self.segments,
        )
    }
}

/// Adapts `skrifa::PathSink` (Y-up pixel coordinates) to `AnalyticalRasterizer` (Y-down).
pub struct SkrifaPathAdapter<'a> {
    pub rasterizer: &'a mut AnalyticalRasterizer,
    pub subpixel_dx: f32,
}

impl skrifa::PathSink for SkrifaPathAdapter<'_> {
    #[inline]
    fn move_to(&mut self, x: f32, y: f32) {
        self.rasterizer.move_to(x + self.subpixel_dx, -y);
    }

    #[inline]
    fn line_to(&mut self, x: f32, y: f32) {
        self.rasterizer.line_to(x + self.subpixel_dx, -y);
    }

    #[inline]
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.rasterizer
            .quad_to(cx0 + self.subpixel_dx, -cy0, x + self.subpixel_dx, -y);
    }

    #[inline]
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.rasterizer.curve_to(
            cx0 + self.subpixel_dx,
            -cy0,
            cx1 + self.subpixel_dx,
            -cy1,
            x + self.subpixel_dx,
            -y,
        );
    }

    #[inline]
    fn close(&mut self) {
        self.rasterizer.close();
    }
}

/// Rasterizes an SWF `DefineFont2`/`3` glyph shape (Y-down EM twips) to an analytical-AA bitmap.
fn rasterize_swf_glyph_reusing(
    shape: &swf::Shape,
    em_twip_to_screen_px: f32,
    subpixel_dx: f32,
    thickness: f32,
    segments: Vec<Segment>,
    coverage: &mut Vec<f32>,
) -> (RasterizeResult, Vec<Segment>) {
    let distilled = DistilledShape::from(shape);
    let mut rasterizer = AnalyticalRasterizer::with_segments(segments);

    for path in distilled.paths {
        if let DrawPath::Fill { commands, .. } = path {
            for cmd in commands {
                match cmd {
                    DrawCommand::MoveTo(pt) => {
                        rasterizer.move_to(
                            pt.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            pt.y.get() as f32 * em_twip_to_screen_px,
                        );
                    }
                    DrawCommand::LineTo(pt) => {
                        rasterizer.line_to(
                            pt.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            pt.y.get() as f32 * em_twip_to_screen_px,
                        );
                    }
                    DrawCommand::QuadraticCurveTo { control, anchor } => {
                        rasterizer.quad_to(
                            control.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            control.y.get() as f32 * em_twip_to_screen_px,
                            anchor.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            anchor.y.get() as f32 * em_twip_to_screen_px,
                        );
                    }
                    DrawCommand::CubicCurveTo {
                        control_a,
                        control_b,
                        anchor,
                    } => {
                        rasterizer.curve_to(
                            control_a.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            control_a.y.get() as f32 * em_twip_to_screen_px,
                            control_b.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            control_b.y.get() as f32 * em_twip_to_screen_px,
                            anchor.x.get() as f32 * em_twip_to_screen_px + subpixel_dx,
                            anchor.y.get() as f32 * em_twip_to_screen_px,
                        );
                    }
                }
            }
            rasterizer.close();
        }
    }

    rasterizer.finish_reusing(thickness, coverage)
}

#[derive(Copy, Clone, Debug, Eq, PartialEq, Hash)]
struct GlyphCacheKey {
    font_id: u64,
    character: char,
    /// `screen_ppem * 4.0`, rounded (0.25 px quantization).
    ppem_q: u16,
    /// Horizontal subpixel phase in `0..4`.
    subpixel_x: u8,
    /// Rounded thickness clamped to `[-200, 200]`.
    thickness_q: i16,
}

#[derive(Clone, Debug)]
pub enum CachedGlyph {
    Glyph {
        atlas_glyph: FontAtlasGlyph,
        offset_x: i32,
        offset_y: i32,
    },
    Empty,
    FallbackVector,
}

struct CacheEntry {
    glyph: CachedGlyph,
    last_used_tick: u64,
}

/// Shared screen-space hinted analytical-AA glyph cache and atlas for embedded fonts.
pub struct EmbeddedGlyphCache {
    atlases: FontAtlases,
    entries: FnvHashMap<GlyphCacheKey, CacheEntry>,
    scalers: FnvHashMap<(u64, u16), skrifa::ScalerFont>,
    scratch_segments: Vec<Segment>,
    scratch_coverage: Vec<f32>,
    tick: u64,
}

impl std::fmt::Debug for EmbeddedGlyphCache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EmbeddedGlyphCache")
            .field("entries", &self.entries.len())
            .field("scalers", &self.scalers.len())
            .field("tick", &self.tick)
            .finish()
    }
}

impl Default for EmbeddedGlyphCache {
    fn default() -> Self {
        Self::new()
    }
}

impl EmbeddedGlyphCache {
    pub fn new() -> Self {
        Self {
            atlases: FontAtlases::new(),
            entries: FnvHashMap::default(),
            scalers: FnvHashMap::default(),
            scratch_segments: Vec::new(),
            scratch_coverage: Vec::new(),
            tick: 0,
        }
    }

    pub(crate) fn rasterize_skrifa(
        &mut self,
        font_id: u64,
        ppem_q: u16,
        skrifa_font: &skrifa::Font,
        glyph_id: skrifa::GlyphId,
        subpixel_dx: f32,
        thickness: f32,
    ) -> CachedGlyph {
        let mut rasterizer =
            AnalyticalRasterizer::with_segments(std::mem::take(&mut self.scratch_segments));
        let draw_ok = {
            let scaler = self.get_or_create_scaler(font_id, ppem_q, skrifa_font);
            let Some(outline) = scaler.outline(glyph_id) else {
                self.scratch_segments = rasterizer.segments;
                return CachedGlyph::Empty;
            };
            let mut adapter = SkrifaPathAdapter {
                rasterizer: &mut rasterizer,
                subpixel_dx,
            };
            outline
                .draw(skrifa::DrawMemory::Scratch, &mut adapter)
                .is_ok()
        };
        if !draw_ok {
            self.scratch_segments = rasterizer.segments;
            return CachedGlyph::FallbackVector;
        }
        let (res, segs) = rasterizer.finish_reusing(thickness, &mut self.scratch_coverage);
        self.scratch_segments = segs;
        match res {
            Ok(Some((bitmap, ox, oy))) => self.pack_bitmap(bitmap, ox, oy),
            Ok(None) => CachedGlyph::Empty,
            Err(()) => CachedGlyph::FallbackVector,
        }
    }

    pub(crate) fn rasterize_swf(
        &mut self,
        shape: &swf::Shape,
        scale: f32,
        subpixel_dx: f32,
        thickness: f32,
    ) -> CachedGlyph {
        let segs = std::mem::take(&mut self.scratch_segments);
        let (res, segs) = rasterize_swf_glyph_reusing(
            shape,
            scale,
            subpixel_dx,
            thickness,
            segs,
            &mut self.scratch_coverage,
        );
        self.scratch_segments = segs;
        match res {
            Ok(Some((bitmap, ox, oy))) => self.pack_bitmap(bitmap, ox, oy),
            Ok(None) => CachedGlyph::Empty,
            Err(()) => CachedGlyph::FallbackVector,
        }
    }

    pub fn pack_bitmap(
        &self,
        bitmap: Bitmap<'static>,
        offset_x: i32,
        offset_y: i32,
    ) -> CachedGlyph {
        let atlas_glyph = self
            .atlases
            .rgba()
            .new_glyph(bitmap, Twips::ZERO, Twips::ZERO);
        CachedGlyph::Glyph {
            atlas_glyph,
            offset_x,
            offset_y,
        }
    }

    pub fn get_or_create_scaler(
        &mut self,
        font_id: u64,
        ppem_q: u16,
        skrifa_font: &skrifa::Font,
    ) -> &skrifa::ScalerFont {
        if self.scalers.len() >= MAX_SCALER_ENTRIES
            && !self.scalers.contains_key(&(font_id, ppem_q))
        {
            self.scalers.clear();
        }
        self.scalers.entry((font_id, ppem_q)).or_insert_with(|| {
            let ppem = ppem_q as f32 * 0.25;
            let hint_options = skrifa::HintOptions::auto_fallback()
                .with_target(skrifa::RasterTarget::Light)
                .with_symmetric_rendering(false)
                .with_preserve_linear_metrics(true);
            skrifa::ScalerFont::hinted(skrifa_font.clone(), ppem, hint_options)
        })
    }

    pub(crate) fn get_or_rasterize(
        &mut self,
        font: Font<'_>,
        character: char,
        glyph: &crate::font::Glyph,
        screen_ppem: f32,
        subpixel_x: u8,
        thickness: f32,
    ) -> CachedGlyph {
        let ppem_q = (screen_ppem * 4.0).round().clamp(16.0, 512.0) as u16;
        let subpixel_x = subpixel_x.min(3);
        let thickness_q = thickness.round().clamp(-200.0, 200.0) as i16;
        let key = GlyphCacheKey {
            font_id: font.id(),
            character,
            ppem_q,
            subpixel_x,
            thickness_q,
        };

        self.tick = self.tick.wrapping_add(1);
        let current_tick = self.tick;

        if let Some(entry) = self.entries.get_mut(&key) {
            entry.last_used_tick = current_tick;
            return entry.glyph.clone();
        }

        if self.entries.len() >= MAX_CACHE_ENTRIES {
            self.evict_oldest_half();
        }

        let ppem_quantized = ppem_q as f32 * 0.25;
        let cached = font.rasterize_for_atlas(
            character,
            glyph,
            ppem_q,
            ppem_quantized,
            subpixel_x,
            thickness_q as f32,
            self,
        );
        self.entries.insert(
            key,
            CacheEntry {
                glyph: cached.clone(),
                last_used_tick: current_tick,
            },
        );
        cached
    }

    fn evict_oldest_half(&mut self) {
        if self.entries.len() < 2 {
            self.entries.clear();
            return;
        }
        let mut ticks: Vec<u64> = self.entries.values().map(|e| e.last_used_tick).collect();
        let mid = ticks.len() / 2;
        let (_, &mut median_tick, _) = ticks.select_nth_unstable(mid);
        self.entries
            .retain(|_, entry| entry.last_used_tick > median_tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit_rect(
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        thickness: f32,
    ) -> (Bitmap<'static>, i32, i32) {
        let mut r = AnalyticalRasterizer::new();
        r.move_to(x0, y0);
        r.line_to(x1, y0);
        r.line_to(x1, y1);
        r.line_to(x0, y1);
        r.close();
        r.finish(thickness).expect("valid").expect("non-empty")
    }

    fn alpha_at(bitmap: &Bitmap<'_>, x: u32, y: u32) -> u8 {
        let idx = ((y * bitmap.width() + x) * 4) as usize;
        let data = bitmap.data();
        assert_eq!(data[idx], data[idx + 3], "premultiplied white R == A");
        assert_eq!(data[idx + 1], data[idx + 3], "premultiplied white G == A");
        assert_eq!(data[idx + 2], data[idx + 3], "premultiplied white B == A");
        data[idx + 3]
    }

    #[test]
    fn unit_square_exact_coverage() {
        let (bmp, ox, oy) = unit_rect(2.0, 3.0, 4.0, 5.0, 0.0);
        assert_eq!((ox, oy), (2, 3));
        assert_eq!((bmp.width(), bmp.height()), (2, 2));
        for y in 0..2 {
            for x in 0..2 {
                assert_eq!(alpha_at(&bmp, x, y), 255);
            }
        }
    }

    #[test]
    fn half_pixel_vertical_strip_coverage() {
        let (bmp, _, _) = unit_rect(0.25, 0.0, 0.75, 2.0, 0.0);
        assert_eq!((bmp.width(), bmp.height()), (1, 2));
        let a0 = alpha_at(&bmp, 0, 0);
        assert!((126..=129).contains(&a0), "expected ~128, got {a0}");
        assert_eq!(a0, alpha_at(&bmp, 0, 1));
    }

    #[test]
    fn diagonal_triangle_coverage() {
        let mut r = AnalyticalRasterizer::new();
        r.move_to(0.0, 0.0);
        r.line_to(1.0, 1.0);
        r.line_to(0.0, 1.0);
        r.close();
        let (bmp, _, _) = r.finish(0.0).expect("valid").expect("non-empty");
        assert_eq!((bmp.width(), bmp.height()), (1, 1));
        let a = alpha_at(&bmp, 0, 0);
        assert!((126..=129).contains(&a), "expected ~128, got {a}");
    }

    #[test]
    fn bezier_curve_smooth_antialiasing() {
        let mut r = AnalyticalRasterizer::new();
        r.move_to(0.0, 10.0);
        r.curve_to(0.0, 0.0, 10.0, 0.0, 10.0, 10.0);
        r.close();
        let (bmp, _, _) = r.finish(0.0).expect("valid").expect("non-empty");
        let mut intermediate = 0;
        for px in bmp.data().as_chunks::<4>().0 {
            if px[3] > 0 && px[3] < 255 {
                intermediate += 1;
            }
        }
        assert!(
            intermediate >= 8,
            "expected smooth intermediate AA pixels, got {intermediate}"
        );
    }

    #[test]
    fn subpixel_phase_shifts_centroid() {
        let (bmp0, ox0, _) = unit_rect(0.0, 0.0, 1.0, 1.0, 0.0);
        let (bmp1, ox1, _) = unit_rect(0.25, 0.0, 1.25, 1.0, 0.0);
        let centroid = |b: &Bitmap<'_>, ox: i32| -> f32 {
            let mut sum = 0.0_f32;
            let mut wsum = 0.0_f32;
            for x in 0..b.width() {
                let a = alpha_at(b, x, 0) as f32;
                sum += a * (ox as f32 + x as f32 + 0.5);
                wsum += a;
            }
            sum / wsum
        };
        let c0 = centroid(&bmp0, ox0);
        let c1 = centroid(&bmp1, ox1);
        assert!((c1 - c0 - 0.25).abs() < 0.02, "c0={c0}, c1={c1}");
    }

    #[test]
    fn thickness_gamma_adjusts_edge_coverage() {
        let (thin, _, _) = unit_rect(0.25, 0.0, 0.75, 1.0, -150.0);
        let (normal, _, _) = unit_rect(0.25, 0.0, 0.75, 1.0, 0.0);
        let (thick, _, _) = unit_rect(0.25, 0.0, 0.75, 1.0, 150.0);
        let a_thin = alpha_at(&thin, 0, 0);
        let a_norm = alpha_at(&normal, 0, 0);
        let a_thick = alpha_at(&thick, 0, 0);
        assert!(
            a_thin < a_norm && a_norm < a_thick,
            "{a_thin} < {a_norm} < {a_thick}"
        );
    }

    #[test]
    fn cache_eviction_reuses_atlas_space() {
        let mut cache = EmbeddedGlyphCache::new();
        for i in 0..10u64 {
            let (bmp, ox, oy) = unit_rect(0.0, 0.0, 2.0, 2.0, 0.0);
            let cached = cache.pack_bitmap(bmp, ox, oy);
            let key = GlyphCacheKey {
                font_id: i,
                character: 'A',
                ppem_q: 48,
                subpixel_x: 0,
                thickness_q: 0,
            };
            cache.tick += 1;
            cache.entries.insert(
                key,
                CacheEntry {
                    glyph: cached,
                    last_used_tick: cache.tick,
                },
            );
        }
        assert_eq!(cache.entries.len(), 10);
        cache.evict_oldest_half();
        assert!(cache.entries.len() <= 5);
        assert!(!cache.entries.is_empty());
        // Dropping evicted entries returned their regions to the shared atlas page.
        assert_eq!(cache.atlases.rgba().pages().len(), 1);
    }
}
