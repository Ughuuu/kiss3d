//! How much a UI pass drew: the pixels its triangles fill, counted from the
//! tessellated meshes. On a GPU that fills slowly this is what a frame of UI
//! costs, and a layer drawn under another is paid for all the same.

use egui::epaint::Primitive;
use egui::{Pos2, Rect};

/// What one UI pass drew.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UiCoverage {
    /// The area its triangles fill inside their clip rectangles, in screens:
    /// 1.0 is every pixel filled once, 3.0 three layers deep on average.
    pub layers: f32,
    /// The triangles drawn.
    pub triangles: u32,
    /// The meshes, each a draw call.
    pub draws: u32,
}

/// What `primitives` fill of a screen of `size` points.
pub fn coverage(primitives: &[egui::ClippedPrimitive], size: [f32; 2]) -> UiCoverage {
    let screen = Rect::from_min_size(Pos2::ZERO, size.into());
    let mut out = UiCoverage::default();
    let mut filled = 0.0_f64;
    for clipped in primitives {
        let Primitive::Mesh(mesh) = &clipped.primitive else {
            continue;
        };
        let clip = clipped.clip_rect.intersect(screen);
        if !clip.is_positive() {
            continue;
        }
        out.draws += 1;
        for corners in mesh.indices.as_chunks::<3>().0 {
            let at = |i: u32| mesh.vertices.get(i as usize).map(|v| v.pos);
            let (Some(a), Some(b), Some(c)) = (at(corners[0]), at(corners[1]), at(corners[2]))
            else {
                continue;
            };
            out.triangles += 1;
            filled += f64::from(clipped_area([a, b, c], clip));
        }
    }
    let whole = f64::from(screen.area());
    if whole > 0.0 {
        #[allow(clippy::cast_possible_truncation)]
        {
            out.layers = (filled / whole) as f32;
        }
    }
    out
}

/// The area of `triangle` inside `clip`: the triangle cut by each edge of the
/// rectangle in turn, which leaves at most seven corners.
fn clipped_area(triangle: [Pos2; 3], clip: Rect) -> f32 {
    let bounds = Rect::from_points(&triangle);
    if !bounds.intersects(clip) {
        return 0.0;
    }
    if clip.contains_rect(bounds) {
        return area(&triangle);
    }
    let mut corners = [Pos2::ZERO; 8];
    let mut count = 3;
    corners[..3].copy_from_slice(&triangle);
    // Each edge keeps the side `inside` is positive on.
    let edges: [(fn(Pos2) -> f32, f32, f32); 4] = [
        (|p| p.x, 1.0, clip.min.x),
        (|p| p.x, -1.0, -clip.max.x),
        (|p| p.y, 1.0, clip.min.y),
        (|p| p.y, -1.0, -clip.max.y),
    ];
    for (axis, sign, edge) in edges {
        let inside = |p: Pos2| sign * axis(p) - edge;
        let mut kept = [Pos2::ZERO; 8];
        let mut kept_count = 0;
        for i in 0..count {
            let (from, to) = (corners[i], corners[(i + 1) % count]);
            let (d_from, d_to) = (inside(from), inside(to));
            if d_from >= 0.0 {
                kept[kept_count] = from;
                kept_count += 1;
            }
            if (d_from >= 0.0) != (d_to >= 0.0) {
                let t = d_from / (d_from - d_to);
                kept[kept_count] = from + (to - from) * t;
                kept_count += 1;
            }
        }
        corners = kept;
        count = kept_count;
        if count < 3 {
            return 0.0;
        }
    }
    area(&corners[..count])
}

/// A convex polygon's area, whichever way it winds.
fn area(corners: &[Pos2]) -> f32 {
    let mut twice = 0.0;
    for (i, from) in corners.iter().enumerate() {
        let to = corners[(i + 1) % corners.len()];
        twice += from.x * to.y - to.x * from.y;
    }
    twice.abs() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::epaint::{Mesh, Vertex};
    use egui::{pos2, Color32};

    fn quad(rect: Rect, clip: Rect) -> egui::ClippedPrimitive {
        let mut mesh = Mesh::default();
        for pos in [
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ] {
            mesh.vertices.push(Vertex {
                pos,
                uv: Pos2::ZERO,
                color: Color32::WHITE,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        egui::ClippedPrimitive {
            clip_rect: clip,
            primitive: Primitive::Mesh(mesh),
        }
    }

    #[test]
    fn a_screen_drawn_twice_and_a_half_is_two_and_a_half_layers() {
        let screen = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 200.0));
        let half = Rect::from_min_max(pos2(0.0, 0.0), pos2(100.0, 100.0));
        let drawn = [
            quad(screen, screen),
            quad(screen, screen),
            quad(half, screen),
        ];
        let read = coverage(&drawn, [100.0, 200.0]);
        assert!((read.layers - 2.5).abs() < 1e-4, "{:?}", read);
        assert_eq!((read.triangles, read.draws), (6, 3));
    }

    #[test]
    fn what_a_clip_or_the_screen_cuts_off_is_not_filled() {
        let wide = Rect::from_min_max(pos2(-50.0, 25.0), pos2(150.0, 75.0));
        let clip = Rect::from_min_max(pos2(0.0, 0.0), pos2(50.0, 100.0));
        let read = coverage(&[quad(wide, clip)], [100.0, 100.0]);
        assert!((read.layers - 0.25).abs() < 1e-4, "{:?}", read);
        let outside = Rect::from_min_max(pos2(200.0, 0.0), pos2(300.0, 100.0));
        assert_eq!(coverage(&[quad(wide, outside)], [100.0, 100.0]).draws, 0);
    }
}
