// ─────────────────────────────────────────────────────────────────────────────
// N.O.V.A. — TLE Catalog Loader (Real-World Data)
// ─────────────────────────────────────────────────────────────────────────────
use std::fs::File;
use std::io::{BufRead, BufReader};
use sgp4::{Elements, Constants};

use crate::physics::types::{DebrisObject};

pub struct TleLoader;

impl TleLoader {
    pub fn new() -> Self {
        Self
    }

    /// Loads a TLE file and returns a list of DebrisObjects.
    pub fn load_from_file(&self, path: &str, max_objects: usize) -> Vec<DebrisObject> {
        let file = match File::open(path) {
            Ok(f) => f,
            Err(_) => return Vec::new(),
        };
        
        let reader = BufReader::new(file);
        let mut lines = reader.lines();
        let mut catalog = Vec::new();
        
        // TLEs come in 3-line sets (Name, Line 1, Line 2)
        while let (Some(Ok(_name)), Some(Ok(l1)), Some(Ok(l2))) = (lines.next(), lines.next(), lines.next()) {
            if catalog.len() >= max_objects { break; }

            if let Ok(elements) = Elements::from_tle(None, l1.as_bytes(), l2.as_bytes()) {
                if let Ok(constants) = Constants::from_elements(&elements) {
                    // Propagate to 0.0 (epoch time) to get initial state
                    if let Ok(prediction) = constants.propagate(0.0) {
                        catalog.push(DebrisObject {
                            id: elements.norad_id as u32,
                            position: [
                                prediction.position[0] as f32, 
                                prediction.position[1] as f32, 
                                prediction.position[2] as f32
                            ],
                            velocity: [
                                prediction.velocity[0] as f32, 
                                prediction.velocity[1] as f32, 
                                prediction.velocity[2] as f32
                            ],
                            radius_m: 2.0, 
                            mass_kg: 100.0,
                            uncertainty_1sig: 1.0,
                        });
                    }
                }
            }
        }
        
        catalog
    }
}
