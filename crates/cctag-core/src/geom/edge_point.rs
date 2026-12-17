//! Point de contour issu de Canny, référencé par indice (ADR-0010).

/// Identifiant d'un point de contour dans une `EdgePointCollection`.
pub type EdgeId = u32;

/// Point de contour avec position sous-pixel et gradient.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct EdgePoint {
    /// Position x sous-pixel.
    pub x: f32,
    /// Position y sous-pixel.
    pub y: f32,
    /// Composante x du gradient (non normalisée).
    pub gx: f32,
    /// Composante y du gradient (non normalisée).
    pub gy: f32,
    /// Norme du gradient : `hypot(gx, gy)`.
    pub magnitude: f32,
    /// Nombre de votes reçus lors de l'étape S3.
    pub votes: u32,
    /// Segment auquel le point appartient, rempli par S4.
    pub segment: Option<EdgeId>,
    /// Longueur moyenne de la ligne de champ reconstruite lors du vote.
    pub flow_length: f32,
}

impl EdgePoint {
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

    /// Gradient unitaire. Renvoie `None` si la magnitude est nulle.
    #[inline]
    pub fn unit_gradient(&self) -> Option<(f32, f32)> {
        if self.magnitude <= f32::EPSILON {
            return None;
        }
        Some((self.gx / self.magnitude, self.gy / self.magnitude))
    }

    /// Direction de la ligne de champ : ici la direction du gradient (radiale pour
    /// des ellipses concentriques). Le signe du pas donne l'aller/le retour.
    #[inline]
    pub fn field_direction(&self) -> Option<(f32, f32)> {
        self.unit_gradient()
    }
}
