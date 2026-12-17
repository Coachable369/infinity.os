//! Camera projection shared by the Gravity Wall painter and pointer controller.
use super::{orbit_sine, SpatialState};

#[derive(Clone, Copy, Debug)]
pub struct Camera {
    pub planet: Option<usize>,
    pub overview: bool,
    pub formation: [u8; 16],
    pub phase: i32,
    /// Height / width in thousandths, shared with pointer projection.
    pub aspect: i32,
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
    // FUNC: flight
    // DESC: Gives both travel directions the same continuous galaxy-to-system camera coordinate.
    // ------------------=
    pub fn flight(self) -> i32 {
        if self.planet.is_some() { 255 } else if self.overview { 255 - self.approach } else { self.approach }
    }

    // ------------------------=
    // FUNC: zoom_target
    // DESC: Resolves the selected system or its focused root planet, skipping empty camera levels.
    // ------------------=
    pub fn zoom_target(self,state:&SpatialState,focus:usize)->Option<usize> {
        if self.overview {
            let selected=usize::from(state.selected_ring);
            return core::iter::once(selected).chain(0..state.categories.len())
                .find(|&group|self.sun(state,group).is_some());
        }
        if self.planet.is_some() {return None;}
        core::iter::once(focus).chain(0..state.items.len()).find(|&i|
            state.items.get(i).copied().flatten().is_some_and(|v|v.collection==state.selected_ring && v.parent.is_none()))
    }
    // ------------------------=
    // FUNC: spiral
    // DESC: Samples a golden spiral with radius multiplied by phi every quarter turn.
    // ------------------=
    pub fn spiral(self, group: usize, step: usize, offset: i32) -> (i32,i32) {
        const RADII: [i32; 65] = [24, 25, 26, 27, 28, 30, 31, 32, 33, 35, 36, 38, 39, 41, 42, 44, 46, 48, 50, 52, 54, 56, 58, 61, 63, 66, 69, 71, 74, 77, 81, 84, 87, 91, 95, 98, 102, 107, 111, 116, 120, 125, 130, 136, 141, 147, 153, 159, 166, 173, 180, 187, 195, 203, 211, 220, 229, 238, 248, 258, 268, 279, 291, 303, 315];
        let angle = self.phase / 2 + group as i32 * 1565 + step as i32 * 1024 / 12 + offset;
        let r = RADII[step];
        (orbit_sine(angle + 1024)*r/1024, orbit_sine(angle)*r/1024)
    }

    // ------------------------=
    // FUNC: project
    // DESC: Banks and dollies toward the selected star, projecting camera-space depth onto a uniformly scaled viewport.
    // ------------------=
    pub fn project(self, target: usize, point: (i32,i32)) -> (i32,i32,i32) {
        let t = self.flight();
        let star = self.spiral(target,64,0);
        let bend = t*(255-t)/255;
        let x = point.0 - star.0*t/255 + star.1*bend/330;
        let z = point.1 - star.1*t/255 - star.0*bend/330;
        let yaw = t * 2;
        let side = (x*orbit_sine(yaw+1024)-z*orbit_sine(yaw))/1024;
        let away = (x*orbit_sine(yaw)+z*orbit_sine(yaw+1024))/1024;
        let depth = (1200 - 800*t/255 + away*(130+t/3)/512).max(260);
        let scale = 1200000/depth;
        let rise = away*(780-t)/1024;
        let roll = -350 + t;
        let px = (side*orbit_sine(roll+1024)-rise*orbit_sine(roll))/1024;
        let py = (side*orbit_sine(roll)+rise*orbit_sine(roll+1024))/1024;
        (500 + (px*scale/1000)*self.aspect/1000, 480 + py*scale/1000, scale)
    }

    // ------------------------=
    // FUNC: sun
    // DESC: Projects an existing idea group as its own star, independent of any idea slot.
    // ------------------=
    pub fn sun(self, state: &SpatialState, group: usize) -> Option<Body> {
        let category = state.categories.get(group)?;
        if self.planet.is_some() || (self.flight() == 255 && group != usize::from(state.selected_ring)) {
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
        let (x,y,scale) = self.project(usize::from(state.selected_ring),self.spiral(group,64,0));
        let diameter = 44*scale/1000;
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
        if self.flight() == 255 && item.collection != state.selected_ring {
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
                    y: 480 + (self.origin.1 - 480) * t / 255,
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
        } else if moon {
            6 + 12*self.flight()/255
        } else {
            17 + 36*self.flight()/255
        };
        Some(Body {
            x: center.x + (orbit_sine(angle + 1024) * radius / 1024)*self.aspect/1000,
            y: center.y + depth * radius / 2100,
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
        } else if moon {
            12 + ordinal * 2 + (40 + ordinal * 2)*self.flight()/255
        } else {
            40 + ordinal * 4 + (175 + ordinal * 6)*self.flight()/255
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
