use crate::context::RenderContext;
use crate::tessellation_cache::{
    Scale9TessellationCache, Tessellation, TessellationCache, TessellationKey, has_drawable_stroke,
};
use ruffle_render::backend::{RenderBackend, ShapeHandle};
use ruffle_render::bitmap::{BitmapHandle, BitmapInfo, BitmapSize, BitmapSource};
use ruffle_render::commands::CommandHandler;
use ruffle_render::matrix::Matrix;
use ruffle_render::shape_utils::{
    DistilledShape, DrawCommand, DrawPath, FillRule, TessellationScale, TriangleVertex,
    cubic_curve_bounds, quadratic_curve_bounds,
};
use std::borrow::Cow;
use std::cell::{OnceCell, RefCell};
use swf::{FillStyle, LineStyle, Point, Rectangle, Twips};

#[derive(Clone, Debug)]
pub struct Drawing {
    render_handle: OnceCell<ShapeHandle>,
    /// Tessellations of this drawing at the scales it has been rendered with.
    /// Only created for drawings with strokes, when they are first rendered,
    /// and boxed as most drawings never need it.
    scaled_handle: OnceCell<Box<RefCell<TessellationCache>>>,
    scale9_cache: Scale9TessellationCache,
    shape_bounds: Rectangle<Twips>,
    edge_bounds: Rectangle<Twips>,
    paths: Vec<DrawingPath>,
    bitmaps: Vec<(BitmapInfo, Matrix)>,
    current_fill: Option<DrawingFill>,
    current_line: Option<DrawingLine>,
    pending_lines: Vec<DrawingLine>,
    cursor: Point<Twips>,
    fill_start: Point<Twips>,
    default_winding_rule: FillRule,
    /// Cached for fast emptiness check.
    is_empty: bool,
    has_drawable_stroke: OnceCell<bool>,
}

impl Default for Drawing {
    fn default() -> Self {
        Self::new()
    }
}

impl Drawing {
    pub fn new() -> Self {
        Self {
            render_handle: OnceCell::new(),
            scaled_handle: OnceCell::new(),
            scale9_cache: Default::default(),
            shape_bounds: Default::default(),
            edge_bounds: Default::default(),
            paths: Vec::new(),
            bitmaps: Vec::new(),
            current_fill: None,
            current_line: None,
            pending_lines: Vec::new(),
            cursor: Point::ZERO,
            fill_start: Point::ZERO,
            default_winding_rule: FillRule::EvenOdd,
            is_empty: true,
            has_drawable_stroke: OnceCell::new(),
        }
    }

    fn mark_dirty(&mut self) {
        self.is_empty = false;
        self.render_handle.take();
        self.scaled_handle.take();
        self.has_drawable_stroke.take();
        self.scale9_cache.clear();
    }

    /// Set fill style and reset fill rule to default.
    pub fn set_fill_style(&mut self, style: Option<FillStyle>) {
        self.new_fill(style, Some(self.default_winding_rule));
    }

    /// Set fill rule and keep the same fill style.
    pub fn set_fill_rule(&mut self, rule: Option<FillRule>) {
        let style = self.current_fill.as_ref().map(|fill| fill.style.clone());
        self.new_fill(style, rule);
    }

    /// Set fill style and rule.
    pub fn new_fill(&mut self, style: Option<FillStyle>, rule: Option<FillRule>) {
        self.close_path();
        if let Some(existing) = self.current_fill.take() {
            self.paths.push(DrawingPath::Fill(existing));
        }
        self.paths
            .extend(self.pending_lines.drain(..).map(DrawingPath::Line));
        if let Some(mut existing) = self.current_line.take() {
            existing.is_closed = self.cursor == self.fill_start;
            let style = existing.style.clone();
            self.paths.push(DrawingPath::Line(existing));
            self.current_line = Some(DrawingLine {
                style,
                commands: vec![DrawCommand::MoveTo(self.cursor)],
                is_closed: false,
            });
        }
        if let Some(style) = style {
            self.current_fill = Some(DrawingFill {
                style,
                rule: rule.unwrap_or(self.default_winding_rule),
                commands: vec![DrawCommand::MoveTo(self.cursor)],
            });
        }
        self.fill_start = self.cursor;
        self.mark_dirty();
    }

    pub fn clear(&mut self) {
        self.current_fill = None;
        self.current_line = None;
        self.pending_lines.clear();
        self.paths.clear();
        self.bitmaps.clear();
        self.edge_bounds = Default::default();
        self.shape_bounds = Default::default();
        self.cursor = Point::ZERO;
        self.fill_start = Point::ZERO;
        self.is_empty = true;
        self.has_drawable_stroke.take();

        // An empty drawing doesn't need to hold onto a `ShapeHandle`.
        self.render_handle.take();
        self.scaled_handle.take();
        self.scale9_cache.clear();
    }

    pub fn set_line_style(&mut self, style: Option<LineStyle>) {
        if let Some(mut existing) = self.current_line.take() {
            existing.is_closed = self.cursor == self.fill_start;
            if self.current_fill.is_some() {
                self.pending_lines.push(existing);
            } else {
                self.paths.push(DrawingPath::Line(existing));
            }
        }
        if let Some(style) = style {
            self.current_line = Some(DrawingLine {
                style,
                commands: vec![DrawCommand::MoveTo(self.cursor)],
                is_closed: false,
            });
        }

        self.mark_dirty();
    }

    pub fn set_line_fill_style(&mut self, fill_style: FillStyle) {
        if let Some(style) = self.current_line.as_ref().map(|l| l.style.clone()) {
            self.set_line_style(Some(style.with_fill_style(fill_style)));
        }
    }

    pub fn draw_command(&mut self, command: DrawCommand) {
        let add_to_bounds = if let DrawCommand::MoveTo(move_to) = &command {
            // Close any pending fills before moving.
            self.close_path();
            self.fill_start = *move_to;
            false
        } else {
            true
        };

        // Add command to current fill.
        if let Some(fill) = &mut self.current_fill {
            fill.commands.push(command.clone());
        }
        // Add command to current line.
        let stroke_width = if let Some(line) = &mut self.current_line {
            line.commands.push(command.clone());
            line.style.width()
        } else {
            Twips::ZERO
        };

        // Expand bounds.
        if add_to_bounds {
            if self.fill_start == self.cursor {
                // If this is the initial command after a move, include the starting point.
                let command = DrawCommand::MoveTo(self.cursor);
                self.shape_bounds =
                    stretch_bounds(&self.shape_bounds, &command, stroke_width, self.cursor);
                self.edge_bounds =
                    stretch_bounds(&self.edge_bounds, &command, Twips::ZERO, self.cursor);
            }
            self.shape_bounds =
                stretch_bounds(&self.shape_bounds, &command, stroke_width, self.cursor);
            self.edge_bounds =
                stretch_bounds(&self.edge_bounds, &command, Twips::ZERO, self.cursor);
        }

        self.cursor = command.end_point();
        self.mark_dirty()
    }

    pub fn has_bitmap_fill(&self) -> bool {
        matches!(
            self.current_fill.as_ref().map(|f| &f.style),
            Some(FillStyle::Bitmap { .. })
        )
    }

    pub fn draw_bitmap_triangles(&mut self, vertices: Vec<TriangleVertex>, indices: Vec<u32>) {
        let Some((bitmap_id, is_smoothed, is_repeating)) =
            self.current_fill
                .as_ref()
                .and_then(|fill| match fill.style {
                    FillStyle::Bitmap {
                        id,
                        is_smoothed,
                        is_repeating,
                        ..
                    } => Some((id, is_smoothed, is_repeating)),
                    _ => None,
                })
        else {
            return;
        };

        if vertices.is_empty() || indices.len() < 3 {
            return;
        }

        // Preserve draw order by flushing any preceding geometry in the active fill.
        self.close_path();
        if let Some(fill) = self.current_fill.as_mut()
            && fill.commands.len() > 1
        {
            let flushed =
                std::mem::replace(&mut fill.commands, vec![DrawCommand::MoveTo(self.cursor)]);
            let style = fill.style.clone();
            let rule = fill.rule;
            self.paths.push(DrawingPath::Fill(DrawingFill {
                style,
                rule,
                commands: flushed,
            }));
        }
        self.paths
            .extend(self.pending_lines.drain(..).map(DrawingPath::Line));

        let stroke_width = self
            .current_line
            .as_ref()
            .map(|l| l.style.width())
            .unwrap_or(Twips::ZERO);
        let half_stroke = stroke_width / 2;

        for tri in indices.as_chunks::<3>().0 {
            let a = vertices[tri[0] as usize].point;
            let b = vertices[tri[1] as usize].point;
            let c = vertices[tri[2] as usize].point;

            for pt in [a, b, c] {
                self.edge_bounds = self.edge_bounds.encompass(pt);
                self.shape_bounds = self
                    .shape_bounds
                    .encompass(Point::new(pt.x - half_stroke, pt.y - half_stroke))
                    .encompass(Point::new(pt.x + half_stroke, pt.y + half_stroke));
            }

            if let Some(line) = &mut self.current_line {
                line.commands.push(DrawCommand::MoveTo(a));
                line.commands.push(DrawCommand::LineTo(b));
                line.commands.push(DrawCommand::LineTo(c));
                line.commands.push(DrawCommand::LineTo(a));
            }
        }

        self.paths
            .push(DrawingPath::BitmapTriangles(DrawingBitmapTriangles {
                bitmap_id,
                is_smoothed,
                is_repeating,
                vertices,
                indices,
            }));
        self.mark_dirty();
    }

    /// Every fill needs its own ID, because its matrix is stored with the bitmap.
    pub fn add_bitmap(&mut self, bitmap: BitmapInfo, fill_matrix: Matrix) -> u16 {
        let id = self.bitmaps.len() as u16;
        self.bitmaps.push((bitmap, fill_matrix));
        id
    }

    /// Obtain a `ShapeHandle` that represents this `Drawing`, or `None` if it is empty.
    pub fn register_or_replace(&self, renderer: &mut dyn RenderBackend) -> Option<ShapeHandle> {
        self.register_or_replace_with_transform(renderer, None)
    }

    /// Obtain a `ShapeHandle` that represents this `Drawing` when it is rendered with a
    /// given transform, or `None` if it is empty.
    ///
    /// Drawings with strokes are tessellated for that scale, so that their strokes have the
    /// correct width on screen.
    fn register_or_replace_with_transform(
        &self,
        renderer: &mut dyn RenderBackend,
        matrix: Option<&Matrix>,
    ) -> Option<ShapeHandle> {
        if self.is_empty {
            return None;
        }

        // Fill-only drawings and glyphs keep a single tessellation.
        let mut distilled = None;
        let key = matrix
            .filter(|_| {
                *self.has_drawable_stroke.get_or_init(|| {
                    let shape = self.distill();
                    let has_stroke = has_drawable_stroke(&shape);
                    distilled = Some(shape);
                    has_stroke
                })
            })
            .map(|matrix| TessellationKey::Stretch(TessellationScale::from_matrix(matrix)));
        let shape = || distilled.unwrap_or_else(|| self.distill());
        let Some(key) = key else {
            let handle = self
                .render_handle
                .get_or_init(|| renderer.register_shape(shape(), self));
            return Some(handle.clone());
        };

        let mut cache = self
            .scaled_handle
            .get_or_init(|| Box::new(RefCell::new(TessellationCache::new())))
            .borrow_mut();
        if let Some(tessellation) = cache.find_near_and_touch(key) {
            return Some(tessellation.handle);
        }
        let handle = renderer.register_shape_with_scale(shape(), self, key.scale());
        cache.insert(Tessellation {
            key,
            handle: handle.clone(),
        });
        Some(handle)
    }

    fn distill(&self) -> DistilledShape<'_> {
        let mut paths = Vec::with_capacity(self.paths.len());

        for path in &self.paths {
            match path {
                DrawingPath::Fill(fill) => {
                    paths.push(DrawPath::Fill {
                        style: Cow::Borrowed(&fill.style),
                        commands: fill.commands.to_owned(),
                        winding_rule: fill.rule,
                    });
                }
                DrawingPath::Line(line) => {
                    paths.push(DrawPath::Stroke {
                        style: Cow::Borrowed(&line.style),
                        commands: line.commands.to_owned(),
                        is_closed: line.is_closed,
                    });
                }
                DrawingPath::BitmapTriangles(tris) => {
                    paths.push(DrawPath::BitmapTriangles {
                        bitmap_id: tris.bitmap_id,
                        is_smoothed: tris.is_smoothed,
                        is_repeating: tris.is_repeating,
                        vertices: tris.vertices.clone(),
                        indices: tris.indices.clone(),
                    });
                }
            }
        }

        if let Some(fill) = &self.current_fill {
            paths.push(DrawPath::Fill {
                style: Cow::Borrowed(&fill.style),
                commands: fill.commands.to_owned(),
                winding_rule: fill.rule,
            })
        }

        for line in &self.pending_lines {
            let mut commands = line.commands.to_owned();
            let is_closed = if self.current_fill.is_some() {
                commands.push(DrawCommand::LineTo(self.fill_start));
                true
            } else {
                self.cursor == self.fill_start
            };
            paths.push(DrawPath::Stroke {
                style: Cow::Borrowed(&line.style),
                commands,
                is_closed,
            })
        }

        if let Some(line) = &self.current_line {
            let mut commands = line.commands.to_owned();
            let is_closed = if self.current_fill.is_some() {
                commands.push(DrawCommand::LineTo(self.fill_start));
                true
            } else {
                self.cursor == self.fill_start
            };
            paths.push(DrawPath::Stroke {
                style: Cow::Borrowed(&line.style),
                commands,
                is_closed,
            })
        }

        DistilledShape {
            paths,
            shape_bounds: self.shape_bounds,
            edge_bounds: self.edge_bounds,
            id: 0,
        }
    }

    pub fn render(&self, context: &mut RenderContext) {
        if let Some(scale9) = context.scale9()
            && !self.is_empty
        {
            let mut transform = context.transform_stack.transform();
            transform.matrix *= scale9.sliced_to_local();

            // Slicing already scaled the strokes, so the minimum stroke width has to scale too.
            // Capped, as a child squashed almost flat would need endless detail.
            let key = TessellationKey::Scale((1.0 / scale9.stroke_scale()).min(100.0));
            let tessellate = || {
                let shape = scale9.slice(self.distill());
                context
                    .renderer
                    .register_shape_with_scale(shape, self, key.scale())
            };
            let handle = self.scale9_cache.get_or_tessellate(scale9, key, tessellate);

            context.commands.render_shape(handle, transform);
            return;
        }

        let transform = context.transform_stack.transform();
        let matrix = context
            .renderer
            .supports_scaled_shapes()
            .then_some(&transform.matrix);
        if let Some(handle) = self.register_or_replace_with_transform(context.renderer, matrix) {
            context.commands.render_shape(handle, transform);
        }
    }

    pub fn self_bounds(&self, include_strokes: bool) -> Rectangle<Twips> {
        if include_strokes {
            self.shape_bounds
        } else {
            self.edge_bounds
        }
    }

    pub fn hit_test(
        &self,
        point: Point<Twips>,
        local_matrix: &ruffle_render::matrix::Matrix,
    ) -> bool {
        use ruffle_render::shape_utils;
        for path in &self.paths {
            match path {
                DrawingPath::Fill(fill) => {
                    if shape_utils::draw_command_fill_hit_test(&fill.commands, fill.rule, point) {
                        return true;
                    }
                }
                DrawingPath::Line(line) => {
                    if shape_utils::draw_command_stroke_hit_test(
                        &line.commands,
                        line.style.width(),
                        point,
                        local_matrix,
                    ) {
                        return true;
                    }
                }
                DrawingPath::BitmapTriangles(tris) => {
                    for tri in tris.indices.as_chunks::<3>().0 {
                        let a = tris.vertices[tri[0] as usize].point;
                        let b = tris.vertices[tri[1] as usize].point;
                        let c = tris.vertices[tri[2] as usize].point;
                        if point_in_triangle(point, a, b, c) {
                            return true;
                        }
                    }
                }
            }
        }

        // The pending fill will auto-close.
        if let Some(fill) = &self.current_fill
            && shape_utils::draw_command_fill_hit_test(&fill.commands, fill.rule, point)
        {
            return true;
        }

        for line in &self.pending_lines {
            if shape_utils::draw_command_stroke_hit_test(
                &line.commands,
                line.style.width(),
                point,
                local_matrix,
            ) {
                return true;
            }
        }

        if let Some(line) = &self.current_line {
            if shape_utils::draw_command_stroke_hit_test(
                &line.commands,
                line.style.width(),
                point,
                local_matrix,
            ) {
                return true;
            }

            // Stroke auto-closes if part of a fill; also check the closing line segment.
            if self.current_fill.is_some()
                && self.cursor != self.fill_start
                && shape_utils::draw_command_stroke_hit_test(
                    &[
                        DrawCommand::MoveTo(self.cursor),
                        DrawCommand::LineTo(self.fill_start),
                    ],
                    line.style.width(),
                    point,
                    local_matrix,
                )
            {
                return true;
            }
        }

        false
    }

    // Ensures that the path is closed for a pending fill.
    pub fn close_path(&mut self) {
        if let Some(fill) = &mut self.current_fill
            && self.cursor != self.fill_start
        {
            fill.commands.push(DrawCommand::LineTo(self.fill_start));
            if let Some(line) = &mut self.current_line {
                line.commands.push(DrawCommand::LineTo(self.fill_start));
            }
            self.mark_dirty();
        }
    }
}

impl BitmapSource for Drawing {
    fn bitmap_size(&self, id: u16) -> Option<BitmapSize> {
        self.bitmaps.get(id as usize).map(|(bm, _)| BitmapSize {
            width: bm.width,
            height: bm.height,
        })
    }
    fn bitmap_handle(&self, id: u16, _backend: &mut dyn RenderBackend) -> Option<BitmapHandle> {
        self.bitmaps
            .get(id as usize)
            .map(|(bm, _)| bm.handle.clone())
    }
    fn bitmap_fill_matrix(&self, id: u16) -> Option<Matrix> {
        self.bitmaps.get(id as usize).map(|(_, matrix)| *matrix)
    }
}

#[derive(Debug, Clone)]
struct DrawingFill {
    style: FillStyle,
    rule: FillRule,
    commands: Vec<DrawCommand>,
}

#[derive(Debug, Clone)]
struct DrawingLine {
    style: LineStyle,
    commands: Vec<DrawCommand>,
    is_closed: bool,
}

#[derive(Debug, Clone)]
struct DrawingBitmapTriangles {
    bitmap_id: u16,
    is_smoothed: bool,
    is_repeating: bool,
    vertices: Vec<TriangleVertex>,
    indices: Vec<u32>,
}

#[derive(Debug, Clone)]
enum DrawingPath {
    Fill(DrawingFill),
    Line(DrawingLine),
    BitmapTriangles(DrawingBitmapTriangles),
}

fn point_in_triangle(p: Point<Twips>, a: Point<Twips>, b: Point<Twips>, c: Point<Twips>) -> bool {
    fn cross(o: Point<Twips>, u: Point<Twips>, v: Point<Twips>) -> i64 {
        let ux = (u.x.get() - o.x.get()) as i64;
        let uy = (u.y.get() - o.y.get()) as i64;
        let vx = (v.x.get() - o.x.get()) as i64;
        let vy = (v.y.get() - o.y.get()) as i64;
        ux * vy - uy * vx
    }

    if cross(a, b, c) == 0 {
        return false;
    }

    let d1 = cross(p, a, b);
    let d2 = cross(p, b, c);
    let d3 = cross(p, c, a);

    let has_neg = d1 < 0 || d2 < 0 || d3 < 0;
    let has_pos = d1 > 0 || d2 > 0 || d3 > 0;
    !(has_neg && has_pos)
}

fn stretch_bounds(
    bounds: &Rectangle<Twips>,
    command: &DrawCommand,
    stroke_width: Twips,
    from: Point<Twips>,
) -> Rectangle<Twips> {
    match *command {
        DrawCommand::MoveTo(point) | DrawCommand::LineTo(point) => {
            let radius = stroke_width / 2;
            bounds
                .encompass(Point::new(point.x - radius, point.y - radius))
                .encompass(Point::new(point.x + radius, point.y + radius))
        }
        DrawCommand::QuadraticCurveTo { control, anchor } => {
            bounds.union(&quadratic_curve_bounds(from, stroke_width, control, anchor))
        }
        DrawCommand::CubicCurveTo {
            control_a,
            control_b,
            anchor,
        } => bounds.union(&cubic_curve_bounds(
            from,
            stroke_width,
            control_a,
            control_b,
            anchor,
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ruffle_render::backend::{ViewportDimensions, null::NullRenderer};
    use std::sync::Arc;

    #[test]
    fn hairline_retessellates_when_uniform_scale_doubles() {
        let mut renderer = NullRenderer::new(ViewportDimensions {
            width: 1,
            height: 1,
            scale_factor: 1.0,
        });
        let mut drawing = Drawing::new();
        drawing.set_line_style(Some(LineStyle::new().with_width(Twips::ZERO)));
        drawing.draw_command(DrawCommand::LineTo(Point::new(
            Twips::from_pixels_i32(4),
            Twips::ZERO,
        )));

        let mut register = |matrix| {
            drawing
                .register_or_replace_with_transform(&mut renderer, Some(&matrix))
                .unwrap()
        };
        let first = register(Matrix::IDENTITY);
        let doubled = register(Matrix::scale(2.0, 2.0));
        let restored = register(Matrix::IDENTITY);
        assert!(!Arc::ptr_eq(&first.0, &doubled.0));
        assert!(Arc::ptr_eq(&first.0, &restored.0));
    }

    #[test]
    fn only_drawn_strokes_use_scaled_tessellations() {
        let mut renderer = NullRenderer::new(ViewportDimensions {
            width: 1,
            height: 1,
            scale_factor: 1.0,
        });
        let mut drawing = Drawing::new();
        let horizontal = Matrix::scale(8.0, 1.0);
        let vertical = Matrix::scale(1.0, 8.0);
        let end = Point::new(Twips::from_pixels_i32(4), Twips::ZERO);
        drawing.set_line_style(Some(LineStyle::new().with_width(Twips::ZERO)));
        drawing.draw_command(DrawCommand::MoveTo(Point::ZERO));
        drawing.set_line_style(None);
        let first = drawing
            .register_or_replace_with_transform(&mut renderer, Some(&horizontal))
            .unwrap();
        let second = drawing
            .register_or_replace_with_transform(&mut renderer, Some(&vertical))
            .unwrap();
        assert!(Arc::ptr_eq(&first.0, &second.0));

        drawing.set_fill_style(Some(FillStyle::Color(swf::Color::BLACK)));
        drawing.draw_command(DrawCommand::LineTo(end));
        drawing.set_line_style(Some(LineStyle::new().with_width(Twips::from_pixels_i32(8))));
        let first = drawing
            .register_or_replace_with_transform(&mut renderer, Some(&horizontal))
            .unwrap();
        let second = drawing
            .register_or_replace_with_transform(&mut renderer, Some(&vertical))
            .unwrap();
        assert!(!Arc::ptr_eq(&first.0, &second.0));
    }
}
