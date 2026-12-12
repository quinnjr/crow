/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use euclid::default::{Point2D, Rect, Size2D, Transform2D};
use webrender_api::ImageKey;

use crate::base::Epoch;
use crate::canvas::backend::GenericDrawTarget;
use crate::canvas_traits::canvas::*;
use crate::malloc_size_of::MallocSizeOfOps;
use crate::paint_api::CrossProcessPaintApi;
use crate::pixels::Snapshot;
use crate::profile_traits::mem::Report;

// Asserts on WR texture cache update for zero sized image with raw data.
// https://github.com/servo/webrender/blob/main/webrender/src/texture_cache.rs#L1475
const MIN_WR_IMAGE_SIZE: Size2D<u64> = Size2D::new(1, 1);

#[derive(Clone, Copy)]
pub(crate) enum Filter {
    Bilinear,
    Nearest,
}

pub(crate) struct CanvasData<DrawTarget: GenericDrawTarget> {
    draw_target: DrawTarget,
    paint_api: CrossProcessPaintApi,
    image_key: Option<ImageKey>,
}

impl<DrawTarget: GenericDrawTarget> CanvasData<DrawTarget> {
    pub(crate) fn new(
        size: Size2D<u64>,
        paint_api: CrossProcessPaintApi,
    ) -> CanvasData<DrawTarget> {
        CanvasData {
            draw_target: DrawTarget::new(size.max(MIN_WR_IMAGE_SIZE).cast()),
            paint_api,
            image_key: None,
        }
    }

    pub(crate) fn set_image_key(&mut self, image_key: ImageKey) {
        let (descriptor, data) = self.draw_target.image_descriptor_and_serializable_data();
        self.paint_api.add_image(image_key, descriptor, data, false);

        if let Some(old_image_key) = self.image_key.replace(image_key) {
            self.paint_api.delete_image(old_image_key);
        }
    }

    /// Returns memory-usage reports for a canvas.
    ///
    /// Called once for each canvas during memory reporting.
    pub(crate) fn collect_memory_report(
        &self,
        canvas_id: CanvasId,
        ops: &mut MallocSizeOfOps,
    ) -> Vec<Report> {
        let dimensions = self.draw_target.get_size();
        let canvas_info_string = format!(
            "canvas(id={}, {}x{})",
            canvas_id.0, dimensions.width, dimensions.height
        );
        self.draw_target
            .canvas_store_sizes(ops)
            .unwrap_or_default()
            .into_iter()
            .map(|canvas_store_type| Report {
                path: crate::profile_traits::path![
                    "canvas",
                    canvas_info_string,
                    canvas_store_type.name
                ],
                kind: canvas_store_type.kind,
                size: canvas_store_type.size,
            })
            .collect()
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn draw_image(
        &mut self,
        snapshot: Snapshot,
        dest_rect: Rect<f64>,
        source_rect: Rect<f64>,
        smoothing_enabled: bool,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        // We round up the floating pixel values to draw the pixels
        let source_rect = source_rect.ceil();
        // It discards the extra pixels (if any) that won't be painted
        let snapshot = if Rect::from_size(snapshot.size().to_f64()).contains_rect(&source_rect) {
            snapshot.get_rect(source_rect.to_u32())
        } else {
            snapshot
        };

        let writer = |draw_target: &mut DrawTarget, transform| {
            write_image::<DrawTarget>(
                draw_target,
                snapshot,
                dest_rect,
                smoothing_enabled,
                composition_options,
                transform,
            );
        };

        if shadow_options.need_to_draw_shadow() {
            let rect = Rect::new(
                Point2D::new(dest_rect.origin.x as f32, dest_rect.origin.y as f32),
                Size2D::new(dest_rect.size.width as f32, dest_rect.size.height as f32),
            );
            self.draw_target
                .draw_shadow(&rect, transform, shadow_options, composition_options);
        }
        // Then the image itself, over its shadow.
        writer(&mut self.draw_target, transform);
    }

    /// Draw the shadow of text drawn as `text_runs`, as rectangles do theirs.
    fn draw_text_shadow(
        &mut self,
        text_runs: &[TextRun],
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if !shadow_options.need_to_draw_shadow() {
            return;
        }
        let Some(bounds) = text_runs
            .iter()
            .map(|run| run.bounds)
            .reduce(|bounds, run_bounds| bounds.union(&run_bounds))
        else {
            return;
        };
        self.draw_target.draw_shadow(
            &bounds.cast(),
            transform,
            shadow_options,
            composition_options,
        );
    }

    pub(crate) fn fill_text(
        &mut self,
        text_runs: Vec<TextRun>,
        fill_or_stroke_style: FillOrStrokeStyle,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        self.draw_text_shadow(&text_runs, shadow_options, composition_options, transform);
        // Then the text itself, over its shadow.
        self.maybe_bound_shape_with_pattern(
            fill_or_stroke_style,
            composition_options,
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill_text(text_runs, style, composition_options, transform);
            },
        );
    }

    pub(crate) fn stroke_text(
        &mut self,
        text_runs: Vec<TextRun>,
        fill_or_stroke_style: FillOrStrokeStyle,
        line_options: LineOptions,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        self.draw_text_shadow(&text_runs, shadow_options, composition_options, transform);
        // Then the text itself, over its shadow.
        self.maybe_bound_shape_with_pattern(
            fill_or_stroke_style,
            composition_options,
            transform,
            |self_, style| {
                self_.draw_target.stroke_text(
                    text_runs,
                    style,
                    line_options,
                    composition_options,
                    transform,
                );
            },
        );
    }

    pub(crate) fn fill_rect(
        &mut self,
        rect: &Rect<f32>,
        style: FillOrStrokeStyle,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            self.draw_target
                .draw_shadow(rect, transform, shadow_options, composition_options);
        }
        // Then the shape itself, over its shadow.
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill_rect(rect, style, composition_options, transform);
            },
        );
    }

    pub(crate) fn clear_rect(&mut self, rect: &Rect<f32>, transform: Transform2D<f64>) {
        self.draw_target.clear_rect(rect, transform);
    }

    pub(crate) fn stroke_rect(
        &mut self,
        rect: &Rect<f32>,
        style: FillOrStrokeStyle,
        line_options: LineOptions,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            // As far as the stroke reaches: half the line width, and at a
            // miter join as far as the miter limit lets it.
            let reach = line_options.width / 2. *
                match line_options.join_style {
                    LineJoinStyle::Miter => line_options.miter_limit.max(1.),
                    LineJoinStyle::Round | LineJoinStyle::Bevel => 1.,
                };
            let stroked = rect.inflate(reach as f32, reach as f32);
            self.draw_target
                .draw_shadow(&stroked, transform, shadow_options, composition_options);
        }
        // Then the shape itself, over its shadow.
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            transform,
            |self_, style| {
                self_.draw_target.stroke_rect(
                    rect,
                    style,
                    line_options,
                    composition_options,
                    transform,
                );
            },
        )
    }

    pub(crate) fn fill_path(
        &mut self,
        path: &Path,
        fill_rule: FillRule,
        style: FillOrStrokeStyle,
        _shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill(path, fill_rule, style, composition_options, transform)
            },
        )
    }

    pub(crate) fn stroke_path(
        &mut self,
        path: &Path,
        style: FillOrStrokeStyle,
        line_options: LineOptions,
        _shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .stroke(path, style, line_options, composition_options, transform);
            },
        )
    }

    pub(crate) fn clip_path(
        &mut self,
        path: &Path,
        fill_rule: FillRule,
        transform: Transform2D<f64>,
    ) {
        self.draw_target.push_clip(path, fill_rule, transform);
    }

    /// <https://html.spec.whatwg.org/multipage/#reset-the-rendering-context-to-its-default-state>
    pub(crate) fn recreate(&mut self, size: Option<Size2D<u64>>) {
        let size = size
            .unwrap_or_else(|| self.draw_target.get_size().to_u64())
            .max(MIN_WR_IMAGE_SIZE);

        // Step 1. Clear canvas's bitmap to transparent black.
        self.draw_target = self
            .draw_target
            .create_similar_draw_target(&Size2D::new(size.width, size.height).cast());

        self.update_image_rendering(None);
    }

    /// Update image in WebRender
    pub(crate) fn update_image_rendering(&mut self, canvas_epoch: Option<Epoch>) {
        let Some(image_key) = self.image_key else {
            return;
        };

        let (descriptor, data) = {
            let _span =
                crate::profile_traits::trace_span!("image_descriptor_and_serializable_data")
                    .entered();
            self.draw_target.image_descriptor_and_serializable_data()
        };

        self.paint_api
            .update_image(image_key, descriptor, data, canvas_epoch);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-context-2d-putimagedata>
    pub(crate) fn put_image_data(&mut self, snapshot: Snapshot, rect: Rect<u32>) {
        assert_eq!(rect.size, snapshot.size());
        let source_surface = self
            .draw_target
            .create_source_surface_from_data(snapshot)
            .unwrap();
        self.draw_target.copy_surface(
            source_surface,
            Rect::from_size(rect.size.to_i32()),
            rect.origin.to_i32(),
        );
    }

    /// Draw a shape with `style`, clipped to the pattern's extent along the
    /// axes along which a pattern style does not repeat, as the pattern's
    /// own transform and then `transform` place it. Shapes are not clipped
    /// along the axes along which it repeats.
    fn maybe_bound_shape_with_pattern<F>(
        &mut self,
        style: FillOrStrokeStyle,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
        draw_shape: F,
    ) where
        F: FnOnce(&mut Self, FillOrStrokeStyle),
    {
        let FillOrStrokeStyle::Surface(ref pattern) = style else {
            draw_shape(self, style);
            return;
        };
        // Clear operations are also unbounded.
        if matches!(
            composition_options.composition_operation,
            CompositionOrBlending::Composition(CompositionStyle::Clear)
        ) {
            draw_shape(self, style);
            return;
        }
        // The clip is where the pattern's rectangle, which the pattern's
        // transform and then `transform` place on the canvas, covers the
        // canvas, along the axes along which it does not repeat: the canvas,
        // a pixel larger, cut by the lines the rectangle's edges lie on. Being
        // within the canvas, it stays finite however extreme the transforms
        // are, and the lines keep it exact when they rotate or skew it.
        let to_canvas = pattern.transform.cast::<f64>().then(&transform);
        let Some(to_pattern) = to_canvas
            .inverse()
            .filter(|to_pattern| to_pattern.to_array().iter().all(|value| value.is_finite()))
        else {
            // A pattern squashed flat, or a shape that is, or one whose
            // transform overflows, paints nothing, whether it repeats or not:
            // it is transparent everywhere, which some operations leave the
            // whole canvas.
            self.draw_target
                .set_source_clip(Some((Path::new(), Transform2D::identity())));
            draw_shape(self, style);
            self.draw_target.set_source_clip(None);
            return;
        };
        if pattern.repeat_x && pattern.repeat_y {
            draw_shape(self, style);
            return;
        }
        let canvas = Rect::from_size(self.draw_target.get_size().cast::<f64>()).inflate(1., 1.);
        let mut polygon = vec![
            Point2D::new(canvas.min_x(), canvas.min_y()),
            Point2D::new(canvas.max_x(), canvas.min_y()),
            Point2D::new(canvas.max_x(), canvas.max_y()),
            Point2D::new(canvas.min_x(), canvas.max_y()),
        ];
        // Each axis's pattern coordinate is `a * x + b * y + c` at canvas
        // point (x, y), and the pattern spans 0 to `size` along it.
        let axes = [
            (
                pattern.repeat_x,
                (to_pattern.m11, to_pattern.m21, to_pattern.m31),
                pattern.surface_size.width,
            ),
            (
                pattern.repeat_y,
                (to_pattern.m12, to_pattern.m22, to_pattern.m32),
                pattern.surface_size.height,
            ),
        ];
        for (repeats, (a, b, c), size) in axes {
            if repeats {
                continue;
            }
            // Scaled so that no coefficient is larger than 1, for the values
            // at the canvas's corners to stay finite.
            let scale = a.abs().max(b.abs()).max(1.);
            let (a, b, c, size) = (a / scale, b / scale, c / scale, f64::from(size) / scale);
            let coordinate = move |point: Point2D<f64>| a * point.x + b * point.y + c;
            polygon = clip_to_half_plane(&polygon, coordinate);
            polygon = clip_to_half_plane(&polygon, |point| size - coordinate(point));
        }
        let mut clip = Path::new();
        if let Some((first, rest)) = polygon.split_first() {
            clip.move_to(first.x, first.y);
            for point in rest {
                clip.line_to(point.x, point.y);
            }
            clip.close_path();
        }
        self.draw_target
            .set_source_clip(Some((clip, Transform2D::identity())));
        draw_shape(self, style);
        self.draw_target.set_source_clip(None);
    }

    /// It reads image data from the canvas
    /// canvas_size: The size of the canvas we're reading from
    /// read_rect: The area of the canvas we want to read from
    #[satellite_macros::instrument(skip_all)]
    pub(crate) fn read_pixels(&mut self, read_rect: Option<Rect<u32>>) -> Snapshot {
        let canvas_size = self.draw_target.get_size().cast();

        if let Some(read_rect) = read_rect {
            let canvas_rect = Rect::from_size(canvas_size);
            if canvas_rect
                .intersection(&read_rect)
                .is_none_or(|rect| rect.is_empty())
            {
                Snapshot::empty()
            } else {
                self.draw_target.snapshot().get_rect(read_rect)
            }
        } else {
            self.draw_target.snapshot()
        }
    }

    pub(crate) fn pop_clips(&mut self, clips: usize) {
        for _ in 0..clips {
            self.draw_target.pop_clip();
        }
    }
}

impl<D: GenericDrawTarget> Drop for CanvasData<D> {
    fn drop(&mut self) {
        if let Some(image_key) = self.image_key {
            self.paint_api.delete_image(image_key);
        }
    }
}

/// It writes an image to the destination target
/// draw_target: the destination target where the image_data will be copied
/// image_data: Pixel information of the image to be written. It takes RGBA8
/// image_size: The size of the image to be written
/// dest_rect: Area of the destination target where the pixels will be copied
/// smoothing_enabled: It determines if smoothing is applied to the image result
/// premultiply: Determines whenever the image data should be premultiplied or not
fn write_image<DrawTarget: GenericDrawTarget>(
    draw_target: &mut DrawTarget,
    snapshot: Snapshot,
    dest_rect: Rect<f64>,
    smoothing_enabled: bool,
    composition_options: CompositionOptions,
    transform: Transform2D<f64>,
) {
    if snapshot.size().is_empty() {
        return;
    }

    let image_rect = Rect::new(Point2D::zero(), snapshot.size().cast());

    // From spec https://html.spec.whatwg.org/multipage/#dom-context-2d-drawimage
    // When scaling up, if the imageSmoothingEnabled attribute is set to true, the user agent should attempt
    // to apply a smoothing algorithm to the image data when it is scaled.
    // Otherwise, the image must be rendered using nearest-neighbor interpolation.
    let filter = if smoothing_enabled {
        Filter::Bilinear
    } else {
        Filter::Nearest
    };

    let source_surface = draw_target
        .create_source_surface_from_data(snapshot)
        .unwrap();

    draw_target.draw_surface(
        source_surface,
        dest_rect,
        image_rect,
        filter,
        composition_options,
        transform,
    );
}

pub(crate) trait RectToi32 {
    fn ceil(&self) -> Rect<f64>;
}

impl RectToi32 for Rect<f64> {
    fn ceil(&self) -> Rect<f64> {
        Rect::new(
            Point2D::new(self.origin.x.ceil(), self.origin.y.ceil()),
            Size2D::new(self.size.width.ceil(), self.size.height.ceil()),
        )
    }
}

/// The part of the convex `polygon` where `inside` is at least 0, `inside`
/// being linear: the Sutherland-Hodgman algorithm, for one edge.
fn clip_to_half_plane(
    polygon: &[Point2D<f64>],
    inside: impl Fn(Point2D<f64>) -> f64,
) -> Vec<Point2D<f64>> {
    let mut clipped = Vec::with_capacity(polygon.len() + 1);
    for (index, &from) in polygon.iter().enumerate() {
        let to = polygon[(index + 1) % polygon.len()];
        let (from_inside, to_inside) = (inside(from), inside(to));
        if from_inside >= 0. {
            clipped.push(from);
        }
        if (from_inside >= 0.) != (to_inside >= 0.) {
            clipped.push(from.lerp(to, from_inside / (from_inside - to_inside)));
        }
    }
    clipped
}
