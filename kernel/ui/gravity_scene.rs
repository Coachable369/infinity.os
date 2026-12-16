//! Camera projection shared by the Gravity Wall painter and pointer controller.
use super::{orbit_sine, SpatialState};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub system: Option<usize>,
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
    // FUNC: body
    // DESC: Projects the selected system and its immediate satellites, including perspective and the arrival interpolation.
    // ------------------=
    pub fn body(self, state: &SpatialState, index: usize) -> Option<Body> {
        let item = state.items.get(index).copied().flatten()?;
        if item.collection != state.selected_ring {
            return None;
        }
        let central = self.system == Some(index);
        if !central && item.parent.map(usize::from) != self.system {
            return None;
        }
        let siblings = state
            .items
            .iter()
            .flatten()
            .filter(|v| v.collection == item.collection && v.parent == item.parent)
            .count()
            .max(1);
        let order = state.items[..index]
            .iter()
            .flatten()
            .filter(|v| v.collection == item.collection && v.parent == item.parent)
            .count();
        let angle =
            self.phase + (4096 * order / siblings) as i32 + i32::from(item.collection) * 257;
        let depth = orbit_sine(angle);
        let radius = 165 + ((index * 67) % 198) as i32;
        let scale = if self.system.is_some() {
            100 + self.approach * 155 / 255
        } else {
            255
        };
        let (x, y, size) = if central {
            (500, 394, 50 + self.approach * 92 / 255)
        } else {
            (
                500 + orbit_sine(angle + 1024) * radius / 1024 * scale / 255,
                394 + depth * radius / 3300 * scale / 255,
                55 + depth * 16 / 1024,
            )
        };
        let travel = if self.system.is_some() {
            255 - self.approach
        } else {
            0
        };
        Some(Body {
            x: x + (self.origin.0 - 500) * travel / 255,
            y: y + (self.origin.1 - 394) * travel / 255,
            diameter: size,
            depth: if central { 0 } else { depth },
            sprite: if item.parent.is_none() {
                0
            } else {
                1 + index % 3
            },
        })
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
