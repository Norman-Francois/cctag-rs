//! Canny edge point referenced by index (ADR-0010).

/// Identifier of an edge point within an `EdgePointCollection`.
pub type EdgeId = u32;

/// Edge point with subpixel position and image gradient.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct EdgePoint {
    /// Subpixel x coordinate.
    pub x: f32,
    /// Subpixel y coordinate.
    pub y: f32,
    /// Unnormalized x gradient component.
    pub gx: f32,
    /// Unnormalized y gradient component.
    pub gy: f32,
    /// Gradient magnitude: `hypot(gx, gy)`.
    pub magnitude: f32,
    /// Number of votes received during stage S3.
    pub votes: u32,
    /// Segment ID owning this point, populated by stage S4.
    pub segment: Option<EdgeId>,
    /// Mean length of the field line reconstructed during voting.
    pub flow_length: f32,
}

impl EdgePoint {
    /// Creates an edge point at `(x, y)` with unnormalized gradient `(gx, gy)`.
    #[inline]
    pub fn new(x: f32, y: f32, gx: f32, gy: f32) -> Self {
        Self {
            x,
            y,
            gx,
            gy,
            magnitude: gx.hypot(gy),
            votes: 0,
            segment: None,
            flow_length: 0.0,
        }
    }

    /// Unit gradient vector. Returns `None` if the magnitude is zero.
    #[inline]
    pub fn unit_gradient(&self) -> Option<(f32, f32)> {
        if self.magnitude <= f32::EPSILON {
            return None;
        }
        Some((self.gx / self.magnitude, self.gy / self.magnitude))
    }

    /// Field-line direction: the gradient direction (radial for concentric ellipses).
    /// The step sign chooses forward vs. backward traversal.
    #[inline]
    pub fn field_direction(&self) -> Option<(f32, f32)> {
        self.unit_gradient()
    }
}
