//! Camera projection shared by the Gravity Wall painter and pointer controller.
use super::{orbit_sine, SpatialState};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub planet: Option<usize>,
    pub overview: bool,
    pub formation: [u8; 16],
    pub phase: i32,
    pub origin: (i32, i32),
    pub approach: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub x: i32,
    pub y: i32,
    pub diameter: i32,
    pub depth: i32,
    pub sprite: usize,
}
impl Camera {
    // ------------------------=
    // FUNC: sun
    // DESC: Projects an existing idea group as its own star, independent of any idea slot.
    // ------------------=
    pub fn sun(self, state: &SpatialState, group: usize) -> Option<Body> {
        let category = state.categories.get(group)?;
        if self.planet.is_some() || (!self.overview && group != usize::from(state.selected_ring)) {
            return None;
        }
        if category.get().is_empty()
            && !state
                .items
                .iter()
                .flatten()
                .any(|v| usize::from(v.collection) == group)
        {
            return None;
        }
        let angle = self.phase + group as i32 * 1024;
        let depth = orbit_sine(angle);
        let (x, y, diameter) = if self.overview {
            (
                500 + orbit_sine(angle + 1024) * 280 / 1024,
                394 + depth * 83 / 1024,
                55 + depth * 10 / 1024,
            )
        } else {
            let t = 255 - self.approach;
            (
                500 + (self.origin.0 - 500) * t / 255,
                394 + (self.origin.1 - 394) * t / 255,
                55 + self.approach * 78 / 255,
            )
        };
        Some(Body {
            x,
            y,
            diameter,
            depth: 0,
            sprite: 0,
        })
    }
    // ------------------------=
    // FUNC: body
    // DESC: Composes each planet orbit with its sun position and each moon orbit with its planet position.
    // ------------------=
    pub fn body(self, state: &SpatialState, index: usize) -> Option<Body> {
        let item = state.items.get(index).copied().flatten()?;
        if !self.overview && item.collection != state.selected_ring {
            return None;
        }
        let mut parent = item.parent.map(usize::from);
        // Display older, deeper idea trees as moons of their original root planet.
        for _ in 0..state.items.len() {
            let Some(i) = parent else {
                break;
            };
            let ancestor = state.items.get(i)?.as_ref()?;
            let Some(next) = ancestor.parent else {
                break;
            };
            parent = Some(usize::from(next));
        }
        if parent.is_some_and(|i| {
            state
                .items
                .get(i)
                .and_then(|v| v.as_ref())
                .is_none_or(|v| v.parent.is_some())
        }) {
            return None;
        }
        if let Some(focused) = self.planet {
            if index == focused {
                let t = 255 - self.approach;
                return Some(Body {
                    x: 500 + (self.origin.0 - 500) * t / 255,
                    y: 394 + (self.origin.1 - 394) * t / 255,
                    diameter: 55 + self.approach * 145 / 255,
                    depth: 0,
                    sprite: 1 + index % 3,
                });
            }
            if parent != Some(focused) {
                return None;
            }
        }
        let (center, moon) = if let Some(p) = parent {
            let primary = state.items.get(p)?.as_ref()?;
            // Older records can contain deeper branches. Only descend one level in a wide view.
            if self.planet != Some(p) && primary.parent.is_some() {
                return None;
            }
            (self.body(state, p)?, true)
        } else {
            (self.sun(state, usize::from(item.collection))?, false)
        };
        let ordinal = state.items[..index]
            .iter()
            .flatten()
            .filter(|v| v.collection == item.collection && v.parent == item.parent)
            .count() as i32;
        let close = self.planet.is_some();
        let radius = self.radius(moon, ordinal);
        let angle = self.phase * (if moon { 5 } else { 2 } + ordinal % 3) + index as i32 * 1565;
        let depth = orbit_sine(angle);
        let diameter = if close {
            34
        } else if self.overview {
            if moon {
                6
            } else {
                17
            }
        } else if moon {
            18
        } else {
            53
        };
        Some(Body {
            x: center.x + orbit_sine(angle + 1024) * radius / 1024,
            y: center.y + depth * radius / 3000,
            diameter: diameter + depth * diameter / 8192,
            depth: center.depth + depth,
            sprite: if moon { 3 } else { 1 + index % 3 },
        })
    }
    // ------------------------=
    // FUNC: radius
    // DESC: Sets orbit spacing in galaxy, system and planet views using normalized scene coordinates.
    // ------------------=
    pub fn radius(self, moon: bool, ordinal: i32) -> i32 {
        if self.planet.is_some() {
            165 + ordinal * 12
        } else if self.overview {
            if moon {
                12 + ordinal * 2
            } else {
                40 + ordinal * 4
            }
        } else if moon {
            52 + ordinal * 4
        } else {
            215 + ordinal * 10
        }
    }
    // ------------------------=
    // FUNC: order
    // DESC: Orders bounded live idea indices from back to front for painting and reverse-order selection.
    // ------------------=
    pub fn order(self, state: &SpatialState) -> ([usize; 16], usize) {
        let mut result = [0; 16];
        let mut depth = [0; 16];
        let mut len = 0;
        for i in 0..state.items.len() {
            if let Some(b) = self.body(state, i) {
                let mut j = len;
                while j > 0 && depth[j - 1] > b.depth {
                    result[j] = result[j - 1];
                    depth[j] = depth[j - 1];
                    j -= 1;
                }
                result[j] = i;
                depth[j] = b.depth;
                len += 1;
            }
        }
        (result, len)
    }
}
