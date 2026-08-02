/// Axis-aligned rectangle used as a quadtree node's boundary.
#[derive(Clone, Copy)]
struct Rect {
    x: f32,
    y: f32,
    half_w: f32,
    half_h: f32,
}

impl Rect {
    /// Half-open on the right/bottom edges so a point sitting exactly on a
    /// subdivision line belongs to exactly one child, never two (which used
    /// to double-insert boundary-aligned points).
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x - self.half_w
            && px < self.x + self.half_w
            && py >= self.y - self.half_h
            && py < self.y + self.half_h
    }

    /// Conservative rectangle/circle overlap test (treats the circle as its
    /// bounding square) — good enough for a spatial pre-filter.
    fn intersects_circle(&self, cx: f32, cy: f32, r: f32) -> bool {
        let closest_x = cx.clamp(self.x - self.half_w, self.x + self.half_w);
        let closest_y = cy.clamp(self.y - self.half_h, self.y + self.half_h);
        let dx = cx - closest_x;
        let dy = cy - closest_y;
        dx * dx + dy * dy <= r * r
    }
}

const NODE_CAPACITY: usize = 8;
const MAX_DEPTH: u8 = 8;

struct Point {
    x: f32,
    y: f32,
    index: usize,
}

/// Custom point quadtree: rebuilt from scratch once per simulation tick and
/// used to answer "who's near me" queries (food, other creatures) without
/// falling back to an O(n^2) scan across thousands of agents.
pub struct QuadTree {
    boundary: Rect,
    depth: u8,
    points: Vec<Point>,
    children: Option<Box<[QuadTree; 4]>>,
}

impl QuadTree {
    pub fn new(x: f32, y: f32, half_w: f32, half_h: f32) -> Self {
        Self::with_depth(
            Rect {
                x,
                y,
                half_w,
                half_h,
            },
            0,
        )
    }

    fn with_depth(boundary: Rect, depth: u8) -> Self {
        QuadTree {
            boundary,
            depth,
            points: Vec::new(),
            children: None,
        }
    }

    pub fn insert(&mut self, x: f32, y: f32, index: usize) {
        if !self.boundary.contains(x, y) {
            return;
        }

        if self.children.is_none() {
            if self.points.len() < NODE_CAPACITY || self.depth >= MAX_DEPTH {
                self.points.push(Point { x, y, index });
                return;
            }
            self.subdivide();
        }

        if let Some(children) = &mut self.children {
            for child in children.iter_mut() {
                child.insert(x, y, index);
            }
        }
    }

    fn subdivide(&mut self) {
        let Rect {
            x,
            y,
            half_w,
            half_h,
        } = self.boundary;
        let qw = half_w / 2.0;
        let qh = half_h / 2.0;
        let next_depth = self.depth + 1;
        let mut children = [
            QuadTree::with_depth(
                Rect {
                    x: x - qw,
                    y: y - qh,
                    half_w: qw,
                    half_h: qh,
                },
                next_depth,
            ),
            QuadTree::with_depth(
                Rect {
                    x: x + qw,
                    y: y - qh,
                    half_w: qw,
                    half_h: qh,
                },
                next_depth,
            ),
            QuadTree::with_depth(
                Rect {
                    x: x - qw,
                    y: y + qh,
                    half_w: qw,
                    half_h: qh,
                },
                next_depth,
            ),
            QuadTree::with_depth(
                Rect {
                    x: x + qw,
                    y: y + qh,
                    half_w: qw,
                    half_h: qh,
                },
                next_depth,
            ),
        ];
        for p in self.points.drain(..) {
            for child in children.iter_mut() {
                child.insert(p.x, p.y, p.index);
            }
        }
        self.children = Some(Box::new(children));
    }

    /// Appends the indices of every point within `radius` of (cx, cy).
    pub fn query_radius(&self, cx: f32, cy: f32, radius: f32, out: &mut Vec<usize>) {
        if !self.boundary.intersects_circle(cx, cy, radius) {
            return;
        }
        for p in &self.points {
            let dx = p.x - cx;
            let dy = p.y - cy;
            if dx * dx + dy * dy <= radius * radius {
                out.push(p.index);
            }
        }
        if let Some(children) = &self.children {
            for child in children.iter() {
                child.query_radius(cx, cy, radius, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_points_within_radius_and_excludes_far_ones() {
        let mut tree = QuadTree::new(500.0, 500.0, 500.0, 500.0);
        tree.insert(100.0, 100.0, 0);
        tree.insert(105.0, 100.0, 1); // close to point 0
        tree.insert(900.0, 900.0, 2); // far away

        let mut out = Vec::new();
        tree.query_radius(100.0, 100.0, 10.0, &mut out);
        out.sort_unstable();
        assert_eq!(out, vec![0, 1]);
    }

    #[test]
    fn empty_tree_returns_no_matches() {
        let tree = QuadTree::new(500.0, 500.0, 500.0, 500.0);
        let mut out = Vec::new();
        tree.query_radius(0.0, 0.0, 1000.0, &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn handles_many_points_beyond_node_capacity_forcing_subdivision() {
        let mut tree = QuadTree::new(500.0, 500.0, 500.0, 500.0);
        // NODE_CAPACITY is 8; insert enough points to force at least one
        // subdivision and make sure queries still find everything expected.
        for i in 0..200 {
            let x = (i % 20) as f32 * 40.0 + 10.0;
            let y = (i / 20) as f32 * 40.0 + 10.0;
            tree.insert(x, y, i);
        }

        let mut out = Vec::new();
        tree.query_radius(10.0, 10.0, 5.0, &mut out);
        assert_eq!(out, vec![0]);

        let mut all = Vec::new();
        tree.query_radius(500.0, 500.0, 2000.0, &mut all);
        assert_eq!(all.len(), 200);
    }

    #[test]
    fn point_outside_boundary_is_ignored() {
        let mut tree = QuadTree::new(50.0, 50.0, 50.0, 50.0); // covers [0,100]x[0,100]
        tree.insert(500.0, 500.0, 0); // well outside
        let mut out = Vec::new();
        tree.query_radius(500.0, 500.0, 10.0, &mut out);
        assert!(out.is_empty());
    }
}
