// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — 3D Spatial Hash Grid
//
// Maps 3D space into discrete cells and provides O(1) insert/update/remove
// and O(k) sphere-radius queries (k = candidate set size, not N total).
//
// Ported from C++ SpatialHash with idiomatic Rust ownership semantics.
// ─────────────────────────────────────────────────────────────────────────────
use std::collections::HashMap;

use super::types::{DebrisObject, Vec3};

// ── Cell Key ─────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct CellKey(i32, i32, i32);

// ── SpatialHash ───────────────────────────────────────────────────────────────

/// High-performance 3D Spatial Hash for debris neighborhood lookups.
pub struct SpatialHash {
    cell_size_km: f32,
    /// Primary store: id → object (owns all DebrisObjects)
    objects: HashMap<u32, DebrisObject>,
    /// Grid: cell → list of object IDs
    grid: HashMap<CellKey, Vec<u32>>,
}

impl SpatialHash {
    /// Create a new grid. `cell_size_km` controls resolution.
    /// 10 km is a good default for LEO operations.
    pub fn new(cell_size_km: f32) -> Self {
        assert!(cell_size_km > 0.0, "cell_size_km must be positive");
        Self {
            cell_size_km,
            objects: HashMap::with_capacity(16_384),
            grid: HashMap::with_capacity(8_192),
        }
    }

    // ── Private helpers ────────────────────────────────────────────────────

    fn world_to_cell(&self, pos: Vec3) -> CellKey {
        CellKey(
            (pos.x / self.cell_size_km).floor() as i32,
            (pos.y / self.cell_size_km).floor() as i32,
            (pos.z / self.cell_size_km).floor() as i32,
        )
    }

    fn remove_from_grid(&mut self, id: u32, pos: Vec3) {
        let key = self.world_to_cell(pos);
        if let Some(cell) = self.grid.get_mut(&key) {
            cell.retain(|&x| x != id);
            if cell.is_empty() {
                self.grid.remove(&key);
            }
        }
    }

    // ── Mutation ───────────────────────────────────────────────────────────

    /// Insert or overwrite a debris object.
    pub fn insert(&mut self, obj: DebrisObject) {
        if let Some(existing) = self.objects.get(&obj.id) {
            self.remove_from_grid(obj.id, existing.pos_vec());
        }
        let key = self.world_to_cell(obj.pos_vec());
        self.grid.entry(key).or_default().push(obj.id);
        self.objects.insert(obj.id, obj);
    }

    /// Update position — only rehashes the grid entry if the cell changed.
    pub fn update(&mut self, obj: DebrisObject) {
        match self.objects.get(&obj.id) {
            Some(existing) => {
                let old_cell = self.world_to_cell(existing.pos_vec());
                let new_cell = self.world_to_cell(obj.pos_vec());
                if old_cell != new_cell {
                    self.remove_from_grid(obj.id, existing.pos_vec());
                    self.grid.entry(new_cell).or_default().push(obj.id);
                }
            }
            None => {
                let key = self.world_to_cell(obj.pos_vec());
                self.grid.entry(key).or_default().push(obj.id);
            }
        }
        self.objects.insert(obj.id, obj);
    }

    /// Remove a debris object by ID.
    pub fn remove(&mut self, id: u32) {
        if let Some(obj) = self.objects.remove(&id) {
            self.remove_from_grid(id, obj.pos_vec());
        }
    }

    /// Remove all objects (retains allocated memory for reuse).
    pub fn clear(&mut self) {
        self.objects.clear();
        self.grid.clear();
    }

    /// Batch insert — preferred for initial catalog load.
    pub fn populate(&mut self, catalog: impl IntoIterator<Item = DebrisObject>) {
        for obj in catalog {
            self.insert(obj);
        }
    }

    // ── Queries ────────────────────────────────────────────────────────────

    /// Returns references to all objects whose position is within `radius_km`
    /// of `centre`. Uses cell iteration + exact distance check.
    pub fn query_radius(&self, centre: Vec3, radius_km: f32) -> Vec<&DebrisObject> {
        let r2 = radius_km * radius_km;
        let steps = (radius_km / self.cell_size_km).ceil() as i32;
        let base = self.world_to_cell(centre);

        let mut result = Vec::new();
        for dz in -steps..=steps {
            for dy in -steps..=steps {
                for dx in -steps..=steps {
                    let key = CellKey(base.0 + dx, base.1 + dy, base.2 + dz);
                    if let Some(ids) = self.grid.get(&key) {
                        for &id in ids {
                            if let Some(obj) = self.objects.get(&id) {
                                let delta = obj.pos_vec() - centre;
                                if delta.norm_squared() <= r2 {
                                    result.push(obj);
                                }
                            }
                        }
                    }
                }
            }
        }
        result
    }

    /// Returns the `n` nearest objects within `search_radius_km`.
    pub fn nearest_n(&self, centre: Vec3, search_radius_km: f32, n: usize) -> Vec<&DebrisObject> {
        let mut candidates = self.query_radius(centre, search_radius_km);
        candidates.sort_by(|a, b| {
            let da = (a.pos_vec() - centre).norm_squared();
            let db = (b.pos_vec() - centre).norm_squared();
            da.partial_cmp(&db).unwrap()
        });
        candidates.truncate(n);
        candidates
    }

    // ── Stats ──────────────────────────────────────────────────────────────
    pub fn object_count(&self) -> usize { self.objects.len() }
    pub fn cell_count(&self)   -> usize { self.grid.len() }
    pub fn cell_size(&self)    -> f32   { self.cell_size_km }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_insert_and_query() {
        let mut hash = SpatialHash::new(10.0);
        let obj = DebrisObject {
            id: 1,
            position: [5.0, 5.0, 5.0],
            velocity: [0.0, 0.0, 0.0],
            radius_m: 1.0,
            mass_kg: 10.0,
            uncertainty_1sig: 1.0,
        };
        hash.insert(obj);

        let results = hash.query_radius(Vec3::new(5.0, 5.0, 5.0), 1.0);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, 1);
    }

    #[test]
    fn test_boundary_query() {
        let mut hash = SpatialHash::new(10.0);
        let obj = DebrisObject {
            id: 2,
            position: [9.9, 9.9, 9.9],
            velocity: [0.0, 0.0, 0.0],
            radius_m: 1.0,
            mass_kg: 10.0,
            uncertainty_1sig: 1.0,
        };
        hash.insert(obj);

        let results = hash.query_radius(Vec3::new(10.1, 10.1, 10.1), 1.0);
        assert_eq!(results.len(), 1);
    }
}

