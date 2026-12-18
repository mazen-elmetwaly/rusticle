//! Line icons drawn with egui shapes (no icon font). Each is drawn on a
//! 24 × 24 grid scaled into `rect`.

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, pos2};

/// Maps grid coordinates (0..24) into `rect`, and the stroke for its size.
struct Grid {
    rect: Rect,
    s: f32,
    stroke: Stroke,
}

impl Grid {
    fn new(rect: Rect, color: Color32) -> Self {
        let s = rect.width().min(rect.height()) / 24.0;
        Self {
            rect,
            s,
            stroke: Stroke::new((2.0 * s).max(1.25), color),
        }
    }

    fn p(&self, x: f32, y: f32) -> Pos2 {
        let c = self.rect.center();
        pos2(c.x + (x - 12.0) * self.s, c.y + (y - 12.0) * self.s)
    }

    fn line(&self, painter: &Painter, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        painter.add(Shape::line(pts, self.stroke));
    }

    fn closed(&self, painter: &Painter, pts: &[(f32, f32)]) {
        let pts: Vec<Pos2> = pts.iter().map(|&(x, y)| self.p(x, y)).collect();
        painter.add(Shape::closed_line(pts, self.stroke));
    }

    fn circle(&self, painter: &Painter, x: f32, y: f32, r: f32) {
        painter.circle_stroke(self.p(x, y), r * self.s, self.stroke);
    }

    fn dot(&self, painter: &Painter, x: f32, y: f32) {
        painter.circle_filled(self.p(x, y), self.stroke.width * 0.6, self.stroke.color);
    }
}

pub fn crosshair(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.circle(painter, 12.0, 12.0, 7.0);
    for seg in [
        [(12.0, 2.5), (12.0, 7.0)],
        [(12.0, 17.0), (12.0, 21.5)],
        [(2.5, 12.0), (7.0, 12.0)],
        [(17.0, 12.0), (21.5, 12.0)],
    ] {
        g.line(painter, &seg);
    }
    g.dot(painter, 12.0, 12.0);
}

pub fn designer(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.closed(
        painter,
        &[
            (4.0, 20.0),
            (8.0, 20.0),
            (19.0, 9.0),
            (15.0, 5.0),
            (4.0, 16.0),
        ],
    );
    g.line(painter, &[(13.0, 7.0), (17.0, 11.0)]);
}

pub fn move_(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.line(painter, &[(12.0, 3.0), (12.0, 21.0)]);
    g.line(painter, &[(3.0, 12.0), (21.0, 12.0)]);
    for head in [
        [(9.0, 6.0), (12.0, 3.0), (15.0, 6.0)],
        [(9.0, 18.0), (12.0, 21.0), (15.0, 18.0)],
        [(6.0, 9.0), (3.0, 12.0), (6.0, 15.0)],
        [(18.0, 9.0), (21.0, 12.0), (18.0, 15.0)],
    ] {
        g.line(painter, &head);
    }
}

pub fn slots(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.closed(
        painter,
        &[(3.0, 7.0), (21.0, 7.0), (21.0, 17.0), (3.0, 17.0)],
    );
    g.line(painter, &[(7.0, 12.0), (10.0, 12.0)]);
    g.line(painter, &[(14.0, 12.0), (17.0, 12.0)]);
}

pub fn keyboard(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.closed(
        painter,
        &[(3.0, 6.0), (21.0, 6.0), (21.0, 18.0), (3.0, 18.0)],
    );
    for x in [7.0, 12.0, 17.0] {
        g.dot(painter, x, 10.0);
    }
    g.line(painter, &[(7.0, 14.5), (17.0, 14.5)]);
}

pub fn gear(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.circle(painter, 12.0, 12.0, 3.0);
    g.circle(painter, 12.0, 12.0, 6.5);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::FRAC_PI_4;
        let (s, c) = a.sin_cos();
        g.line(
            painter,
            &[
                (12.0 + c * 6.5, 12.0 + s * 6.5),
                (12.0 + c * 9.5, 12.0 + s * 9.5),
            ],
        );
    }
}

/// The outline of a heart, as points on the 24 grid: two round lobes
/// (centres 4.25 either side of the middle) meeting in a point at the bottom.
fn heart_points(g: &Grid) -> Vec<Pos2> {
    const R: f32 = 4.25;
    let mut pts = Vec::with_capacity(28);
    pts.push(g.p(12.0, 20.0));
    for (cx, start, end) in [(7.75_f32, 215.0_f32, 0.0_f32), (16.25, 180.0, -35.0)] {
        for i in 0..=12 {
            let a = (start + (end - start) * i as f32 / 12.0).to_radians();
            pts.push(g.p(cx + R * a.cos(), 9.0 - R * a.sin()));
        }
    }
    pts
}

/// An empty heart (not saved).
pub fn heart(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    painter.add(Shape::closed_line(heart_points(&g), g.stroke));
}

/// A filled heart (saved).
pub fn heart_filled(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    let pts = heart_points(&g);
    // A heart is not convex, so fill it as a fan from a point inside.
    let centre = g.p(12.0, 11.0);
    for pair in pts.windows(2) {
        painter.add(Shape::convex_polygon(
            vec![centre, pair[0], pair[1]],
            color,
            Stroke::NONE,
        ));
    }
    if let (Some(&last), Some(&first)) = (pts.last(), pts.first()) {
        painter.add(Shape::convex_polygon(
            vec![centre, last, first],
            color,
            Stroke::NONE,
        ));
    }
    painter.add(Shape::closed_line(
        pts,
        Stroke::new(g.stroke.width * 0.5, color),
    ));
}

#[expect(dead_code, reason = "the Crosshairs page uses it in Task 9")]
pub fn search(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.circle(painter, 10.5, 10.5, 6.5);
    g.line(painter, &[(15.5, 15.5), (20.5, 20.5)]);
}

/// A small trash can, for deleting a Saved crosshair.
#[expect(dead_code, reason = "the Crosshairs page uses it in Task 9")]
pub fn trash(painter: &Painter, rect: Rect, color: Color32) {
    let g = Grid::new(rect, color);
    g.line(painter, &[(4.0, 7.0), (20.0, 7.0)]);
    g.line(painter, &[(9.0, 7.0), (9.0, 4.0), (15.0, 4.0), (15.0, 7.0)]);
    g.closed(
        painter,
        &[(6.0, 7.0), (18.0, 7.0), (17.0, 20.0), (7.0, 20.0)],
    );
}
