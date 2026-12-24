//! Collection de points de contour indexée (S2, ADR-0010).

use super::canny::EdgeMap;
use crate::geom::{EdgeId, EdgePoint};

const EMPTY_CELL: u32 = u32::MAX;

/// Points de contour stockés dans un `Vec` contigu, adressés par `EdgeId`.
#[derive(Clone, Debug)]
pub struct EdgePointCollection {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Contiguous storage of all edge points addressed by [`EdgeId`].
    pub points: Vec<EdgePoint>,
    /// Grille image → identifiant (`EMPTY_CELL` si vide), pour un accès O(1) compact (4 o/px).
    grid: Vec<u32>,
}

impl EdgePointCollection {
    /// Construit la collection à partir d'une carte de contours.
    /// Les points sont ajoutés dans l'ordre de lecture, donc de façon déterministe.
    pub fn from_edge_map(map: &EdgeMap, max_edges: u32) -> Self {
        let n = map.width as usize * map.height as usize;
        let mut grid = vec![EMPTY_CELL; n];
        let mut points = Vec::new();
        let _ = max_edges; // limite mémoire du C++, pas une limite de lecture.
        for y in 0..map.height {
            for x in 0..map.width {
                let i = y as usize * map.width as usize + x as usize;
                if !(map.strong[i] || map.weak[i]) {
                    continue;
                }
                let id = points.len() as EdgeId;
                points.push(EdgePoint::new(x as f32, y as f32, map.dx[i], map.dy[i]));
                grid[i] = id;
            }
        }
        Self {
            width: map.width,
            height: map.height,
            points,
            grid,
        }
    }

    /// Construit une collection à partir de points déjà calculés (utile pour les tests).
    pub fn from_points(width: u32, height: u32, points: Vec<EdgePoint>) -> Self {
        let mut grid = vec![EMPTY_CELL; width as usize * height as usize];
        for (i, p) in points.iter().enumerate() {
            let x = p.x.round().max(0.0) as u32;
            let y = p.y.round().max(0.0) as u32;
            if x < width && y < height {
                grid[y as usize * width as usize + x as usize] = i as EdgeId;
            }
        }
        Self {
            width,
            height,
            points,
            grid,
        }
    }

    /// Number of stored edge points.
    #[inline]
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Returns `true` if the collection contains no edge points.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Identifiant du point à la position `(x, y)`, s'il existe.
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> Option<EdgeId> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let v = self.grid[y as usize * self.width as usize + x as usize];
        (v != EMPTY_CELL).then_some(v)
    }

    /// Returns a shared reference to the edge point with identifier `id`.
    #[inline]
    pub fn get(&self, id: EdgeId) -> &EdgePoint {
        &self.points[id as usize]
    }

    /// Returns a mutable reference to the edge point with identifier `id`.
    #[inline]
    pub fn get_mut(&mut self, id: EdgeId) -> &mut EdgePoint {
        &mut self.points[id as usize]
    }

    /// Ajoute des votes à un point.
    #[inline]
    pub fn add_votes(&mut self, id: EdgeId, votes: u32) {
        self.get_mut(id).votes += votes;
    }

    /// Points voisins dans une fenêtre carré de demi-taille `radius`, triés par id.
    pub fn neighbors(&self, id: EdgeId, radius: u32) -> Vec<EdgeId> {
        let p = self.get(id);
        let cx = p.x as i32;
        let cy = p.y as i32;
        let r = radius as i32;
        let mut out = Vec::new();
        for y in (cy - r).max(0)..=(cy + r).min(self.height as i32 - 1) {
            for x in (cx - r).max(0)..=(cx + r).min(self.width as i32 - 1) {
                if let Some(other) = self.at(x as u32, y as u32) {
                    if other != id {
                        out.push(other);
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imaging::canny;
    use crate::Params;

    fn collection() -> EdgePointCollection {
        let mut img = image::GrayImage::new(24, 12);
        for y in 0..12 {
            for x in 0..24 {
                img.put_pixel(x, y, image::Luma([if x < 12 { 0 } else { 255 }]));
            }
        }
        let map = canny(&img, &Params::default()).unwrap();
        EdgePointCollection::from_edge_map(&map, 10_000)
    }

    #[test]
    fn indexes_and_neighbors() {
        let points = collection();
        assert!(!points.is_empty());
        let id = points.at(10, 6).or_else(|| points.at(11, 6)).unwrap();
        let p = points.get(id);
        assert!(p.magnitude > 0.0);
        let neighbors = points.neighbors(id, 1);
        assert!(!neighbors.is_empty());
        assert!(neighbors.iter().all(|&n| n != id));
    }

    #[test]
    fn ordering_is_deterministic() {
        let a = collection();
        let b = collection();
        assert_eq!(a.points, b.points);
    }
}
