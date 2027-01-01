//! Player body: axis-aligned box that walks, falls, jumps and collides with solid blocks.
//! One block is one metre.

use crate::parts::Aabb;

/// Half the player's width (box is 0.6 m × 0.6 m footprint).
pub const PLAYER_HALF_WIDTH: f32 = 0.3;
pub const PLAYER_HEIGHT: f32 = 1.8;
/// Eye height above the feet.
pub const EYE_HEIGHT: f32 = 1.62;
/// Gravity in m/s².
pub const GRAVITY: f32 = 25.0;
/// Highest point of a jump above the starting ground, in metres (exactly, without rounding).
pub const JUMP_HEIGHT: f32 = 1.5;
pub const WALK_SPEED: f32 = 4.5;
/// Slowly, to get close to game.
pub const SNEAK_FACTOR: f32 = 0.4;
/// Largest distance moved per collision sub-step, well below one block so nothing tunnels.
/// Swimming: feet this far below the surface (eyes just above it), and slower than walking.
const FLOAT_DEPTH: f32 = 1.35;
pub const SWIM_FACTOR: f32 = 0.7;
const DIVE_SPEED: f32 = 3.0;
const MAX_SUBSTEP: f32 = 0.25;
/// Steps of stairs up to this height are walked up without jumping.
const STEP_UP: f32 = 0.4;
/// Gap left between the box and a block it stops against, so resting contact is never overlap.
const SKIN: f32 = 1e-3;

/// Launch speed so that the apex lies exactly JUMP_HEIGHT above the start: v = √(2·g·h).
pub fn jump_velocity() -> f32 {
    (2.0 * GRAVITY * JUMP_HEIGHT).sqrt()
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// Centre of the feet (bottom face of the box).
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub on_ground: bool,
    /// Walked against a wall in the last step.
    pub blocked: bool,
}

/// What the player wants this step.
#[derive(Clone, Copy, Debug, Default)]
pub struct MoveInput {
    /// Desired horizontal velocity (x, z) in m/s.
    pub wish: [f32; 2],
    pub jump: bool,
    /// How far the feet are below the water surface, 0 on land.
    pub water_depth: f32,
    pub dive: bool,
}

impl Body {
    pub fn new(pos: [f32; 3]) -> Self {
        Self { pos, ..Default::default() }
    }

    /// Advance by `dt` seconds. `solid(x, y, z)` tells whether the block cell at those world
    /// coordinates blocks movement. Gravity is integrated exactly (constant acceleration),
    /// so the jump apex does not depend on the frame rate.
    pub fn step(&mut self, input: MoveInput, dt: f32, solid: &impl Fn(i32, i32, i32) -> bool) {
        self.step_among(input, dt, solid, &[]);
    }

    /// The same between the parts of buildings, given as boxes.
    pub fn step_among(
        &mut self,
        input: MoveInput,
        dt: f32,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) {
        // A floor that was just laid under the feet lifts them.
        if let Some(top) = self.low_top(self.pos, boxes) {
            self.lift(self.pos, top, solid, boxes);
        }
        self.vel[0] = input.wish[0];
        self.vel[2] = input.wish[1];
        let depth = input.water_depth;
        let swims = depth > 1.0;
        if swims {
            // Float up to the surface by itself; no gravity.
            self.vel[1] = if input.dive { -DIVE_SPEED } else { (depth - FLOAT_DEPTH) * 4.0 };
            self.vel[1] = self.vel[1].clamp(-DIVE_SPEED, DIVE_SPEED);
        }
        // At a bank the same jump helps out of the water.
        if input.jump && (self.on_ground || swims && self.blocked && depth < PLAYER_HEIGHT) {
            self.vel[1] = jump_velocity();
            self.on_ground = false;
        }
        let gravity = if swims && self.vel[1] <= DIVE_SPEED { 0.0 } else { GRAVITY };
        self.blocked = false;
        let speed = self.vel.iter().map(|v| v.abs()).fold(0.0, f32::max) + gravity * dt;
        let n = ((speed * dt / MAX_SUBSTEP).ceil() as usize).clamp(1, 64);
        let h = dt / n as f32;
        for _ in 0..n {
            let dy = self.vel[1] * h - 0.5 * gravity * h * h;
            self.vel[1] -= gravity * h;
            if self.move_axis(1, dy, solid, boxes) {
                if dy < 0.0 {
                    self.on_ground = true;
                }
                self.vel[1] = 0.0;
            } else {
                self.on_ground = false;
            }
            for axis in [0, 2] {
                if self.move_axis(axis, self.vel[axis] * h, solid, boxes) {
                    self.vel[axis] = 0.0;
                    self.blocked = true;
                }
            }
        }
    }

    fn extent(axis: usize) -> (f32, f32) {
        if axis == 1 { (0.0, PLAYER_HEIGHT) } else { (PLAYER_HALF_WIDTH, PLAYER_HALF_WIDTH) }
    }

    /// Box corners for a feet position.
    fn aabb(pos: [f32; 3]) -> ([f32; 3], [f32; 3]) {
        let mut min = pos;
        let mut max = pos;
        for axis in 0..3 {
            let (below, above) = Self::extent(axis);
            min[axis] -= below;
            max[axis] += above;
        }
        (min, max)
    }

    /// Whether the box reaches into this block cell (then nothing can be placed there).
    pub fn overlaps(&self, cell: [i32; 3]) -> bool {
        let (min, max) = Self::aabb(self.pos);
        (0..3).all(|a| min[a] < cell[a] as f32 + 1.0 && max[a] > cell[a] as f32)
    }

    /// Highest top of the boxes in the way, if all of them are low enough to step on.
    fn low_top(&self, pos: [f32; 3], boxes: &[Aabb]) -> Option<f32> {
        let (min, max) = Self::aabb(pos);
        let tops = boxes.iter().filter(|b| b.overlaps(min, max)).map(|b| b.max[1]);
        tops.reduce(f32::max).filter(|top| *top <= pos[1] + STEP_UP)
    }

    /// Go to a place at another height if there is room.
    fn lift(
        &mut self,
        [x, _, z]: [f32; 3],
        top: f32,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) -> bool {
        let next = [x, top + SKIN, z];
        let (min, max) = Self::aabb(next);
        let cells = |a: usize| min[a].floor() as i32..max[a].ceil() as i32;
        let blocked = cells(1).any(|y| cells(2).any(|z| cells(0).any(|x| solid(x, y, z))));
        if blocked || boxes.iter().any(|b| b.overlaps(min, max)) {
            return false;
        }
        self.pos = next;
        true
    }

    /// Move along one axis; on collision stop flush against the block. Returns true on collision.
    fn move_axis(
        &mut self,
        axis: usize,
        d: f32,
        solid: &impl Fn(i32, i32, i32) -> bool,
        boxes: &[Aabb],
    ) -> bool {
        if d == 0.0 {
            return false;
        }
        let mut next = self.pos;
        next[axis] += d;
        let (min, max) = Self::aabb(next);
        let lo = min.map(|v| v.floor() as i32);
        let hi = max.map(|v| v.ceil() as i32 - 1);
        let mut hit: Option<i32> = None;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    if solid(x, y, z) {
                        let b = [x, y, z][axis];
                        hit = Some(match hit {
                            None => b,
                            Some(h) if d > 0.0 => h.min(b),
                            Some(h) => h.max(b),
                        });
                    }
                }
            }
        }
        // The side of the first obstacle that the body meets.
        let mut hit = hit.map(|b| if d > 0.0 { b as f32 } else { b as f32 + 1.0 });
        // Whoever stands in a new wall can walk out of it.
        let (now_min, now_max) = Self::aabb(self.pos);
        for b in boxes.iter().filter(|b| b.overlaps(min, max) && !b.overlaps(now_min, now_max)) {
            let side = if d > 0.0 { b.min[axis] } else { b.max[axis] };
            hit = Some(hit.map_or(side, |h| if d > 0.0 { h.min(side) } else { h.max(side) }));
        }
        if axis != 1
            && hit.is_some()
            && self.vel[1] <= 0.0
            && let Some(top) = self.low_top(next, boxes)
            && self.lift(next, top, solid, boxes)
        {
            return false;
        }
        let (below, above) = Self::extent(axis);
        match hit {
            None => self.pos = next,
            // Stop flush (minus the skin), but never move backwards past the start.
            Some(side) if d > 0.0 => self.pos[axis] = (side - above - SKIN).max(self.pos[axis]),
            Some(side) => self.pos[axis] = (side + below + SKIN).min(self.pos[axis]),
        }
        hit.is_some()
    }
}

/// First solid block cell along a ray and the free cell in front of it (voxel traversal,
/// Amanatides & Woo). Starting inside a solid block gives that block for both.
/// `dir` need not be normalised; `max` is in metres along it.
pub fn raycast(
    origin: [f32; 3],
    dir: [f32; 3],
    max: f32,
    solid: impl Fn(i32, i32, i32) -> bool,
) -> Option<([i32; 3], [i32; 3])> {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    if len == 0.0 {
        return None;
    }
    let d = dir.map(|v| v / len);
    let mut cell = origin.map(|v| v.floor() as i32);
    let mut before = cell;
    let step = d.map(|v| if v > 0.0 { 1 } else { -1 });
    // Distance along the ray to the next cell boundary on each axis, and between boundaries.
    let mut next = [0.0f32; 3];
    let mut delta = [f32::INFINITY; 3];
    for a in 0..3 {
        if d[a] != 0.0 {
            delta[a] = 1.0 / d[a].abs();
            let edge = if d[a] > 0.0 { cell[a] as f32 + 1.0 - origin[a] } else { origin[a] - cell[a] as f32 };
            next[a] = edge * delta[a];
        } else {
            next[a] = f32::INFINITY;
        }
    }
    loop {
        if solid(cell[0], cell[1], cell[2]) {
            return Some((cell, before));
        }
        let a = (0..3).min_by(|&i, &j| next[i].total_cmp(&next[j])).unwrap();
        if next[a] > max {
            return None;
        }
        before = cell;
        cell[a] += step[a];
        next[a] += delta[a];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground fills everything below y = 1.
    fn flat(_: i32, y: i32, _: i32) -> bool {
        y < 1
    }

    fn run(body: &mut Body, input: MoveInput, seconds: f32, dt: f32, solid: &impl Fn(i32, i32, i32) -> bool) {
        let mut t = 0.0;
        while t < seconds {
            body.step(input, dt, solid);
            t += dt;
        }
    }

    #[test]
    fn raycast_hits_and_respects_reach() {
        // Looking straight down from 1.6 m above the ground hits the block under the feet.
        assert_eq!(raycast([0.5, 2.6, 0.5], [0.0, -1.0, 0.0], 5.0, flat), Some(([0, 0, 0], [0, 1, 0])));
        // A wall 4 m away is in reach, 6 m away is not.
        let wall = |x: i32, _: i32, _: i32| x >= 4;
        assert_eq!(raycast([0.5, 0.5, 0.5], [1.0, 0.0, 0.0], 5.0, wall), Some(([4, 0, 0], [3, 0, 0])));
        assert_eq!(raycast([-1.5, 0.5, 0.5], [1.0, 0.0, 0.0], 5.0, wall), None);
        // Diagonal rays step through cells without skipping corners.
        let one = |x: i32, y: i32, z: i32| [x, y, z] == [3, 3, 0];
        assert_eq!(raycast([0.5, 0.5, 0.5], [1.0, 1.0, 0.0], 5.0, one).map(|h| h.0), Some([3, 3, 0]));
    }

    #[test]
    fn falls_and_lands_on_ground() {
        let mut b = Body::new([0.5, 10.0, 0.5]);
        run(&mut b, MoveInput::default(), 2.0, 1.0 / 60.0, &flat);
        assert!(b.on_ground);
        assert!((b.pos[1] - 1.0).abs() < 2e-3, "{:?}", b.pos);
    }

    #[test]
    fn jump_apex_is_one_and_a_half_metres() {
        for dt in [1.0 / 600.0, 1.0 / 144.0, 1.0 / 60.0, 1.0 / 30.0] {
            let mut b = Body::new([0.5, 1.0, 0.5]);
            b.step(MoveInput::default(), dt, &flat);
            assert!(b.on_ground);
            let ground = b.pos[1];
            let mut top: f32 = 0.0;
            let mut input = MoveInput { jump: true, ..Default::default() };
            for _ in 0..(2.0 / dt) as usize {
                b.step(input, dt, &flat);
                input.jump = false;
                top = top.max(b.pos[1] - ground);
            }
            // Sampling can only miss the very top by g·dt²/8 (0.0035 m at 30 fps).
            assert!(
                top <= JUMP_HEIGHT + 1e-4 && top >= JUMP_HEIGHT - GRAVITY * dt * dt / 8.0 - 1e-4,
                "dt {dt}: {top}"
            );
            assert!(b.on_ground);
        }
    }

    #[test]
    fn swims_at_the_surface_dives_and_climbs_out() {
        // Water from y = -8 up to 0, a bank rising to y = 0 at x >= 3.
        let bank = |x: i32, y: i32, _: i32| y < -8 || (x >= 3 && y < 0);
        let mut b = Body::new([0.5, 0.0, 0.5]);
        let step = |b: &mut Body, input: MoveInput, seconds: f32| {
            for _ in 0..(seconds * 60.0) as i32 {
                let wet = b.pos[0] < 3.0 && b.pos[1] < 0.0;
                b.step(
                    MoveInput { water_depth: if wet { -b.pos[1] } else { 0.0 }, ..input },
                    1.0 / 60.0,
                    &bank,
                );
            }
        };
        step(&mut b, MoveInput::default(), 4.0);
        assert!((b.pos[1] + FLOAT_DEPTH).abs() < 0.4, "floats at {}", b.pos[1]);
        step(&mut b, MoveInput { dive: true, ..Default::default() }, 1.0);
        assert!(b.pos[1] < -3.0, "dived to {}", b.pos[1]);
        step(&mut b, MoveInput { wish: [3.0, 0.0], jump: true, ..Default::default() }, 4.0);
        assert!(b.pos[0] > 3.5 && b.pos[1] > -0.01, "climbed out to {:?}", b.pos);
    }

    #[test]
    fn overlaps_own_cells_only() {
        let mut b = Body::new([0.5, 1.0, 0.5]);
        b.step(MoveInput::default(), 1.0 / 60.0, &flat);
        assert!(b.overlaps([0, 1, 0]) && b.overlaps([0, 2, 0]));
        assert!(!b.overlaps([0, 0, 0]) && !b.overlaps([0, 3, 0]) && !b.overlaps([1, 1, 0]));
    }

    #[test]
    fn wall_stops_walking() {
        let wall = |x: i32, y: i32, _: i32| y < 1 || (x >= 5 && y < 3);
        let mut b = Body::new([0.5, 1.0, 0.5]);
        let walk = MoveInput { wish: [WALK_SPEED, 0.0], jump: false, ..Default::default() };
        run(&mut b, walk, 3.0, 1.0 / 60.0, &wall);
        assert!((b.pos[0] - (5.0 - PLAYER_HALF_WIDTH)).abs() < 2e-3, "{:?}", b.pos);
        // Two blocks are too high to jump on.
        run(&mut b, MoveInput { jump: true, ..walk }, 3.0, 1.0 / 60.0, &wall);
        run(&mut b, walk, 1.0, 1.0 / 60.0, &wall);
        assert!(b.pos[0] < 5.0 && (b.pos[1] - 1.0).abs() < 2e-3, "{:?}", b.pos);
    }

    #[test]
    fn jumps_onto_one_block_step() {
        let step = |x: i32, y: i32, _: i32| y < 1 || (x >= 5 && y < 2);
        let mut b = Body::new([0.5, 1.0, 0.5]);
        run(
            &mut b,
            MoveInput { wish: [WALK_SPEED, 0.0], jump: true, ..Default::default() },
            1.5,
            1.0 / 60.0,
            &step,
        );
        run(
            &mut b,
            MoveInput { wish: [WALK_SPEED, 0.0], jump: false, ..Default::default() },
            1.0,
            1.0 / 60.0,
            &step,
        );
        assert!(b.pos[0] > 5.0 && (b.pos[1] - 2.0).abs() < 2e-3, "{:?}", b.pos);
    }

    #[test]
    fn fast_fall_does_not_tunnel() {
        let mut b = Body::new([0.5, 15.0, 0.5]);
        b.vel[1] = -200.0;
        b.step(MoveInput::default(), 0.1, &flat);
        assert!((b.pos[1] - 1.0).abs() < 2e-3, "{:?}", b.pos);
    }

    #[test]
    fn head_bumps_ceiling() {
        // Ceiling block at y = 3: free space between y = 1 and 3 is 2 m, enough for 1.8 m.
        let cave = |_: i32, y: i32, _: i32| !(1..3).contains(&y);
        let mut b = Body::new([0.5, 1.0, 0.5]);
        b.step(MoveInput::default(), 1.0 / 60.0, &cave);
        b.step(MoveInput { jump: true, ..Default::default() }, 1.0 / 60.0, &cave);
        let mut top: f32 = 0.0;
        for _ in 0..120 {
            b.step(MoveInput::default(), 1.0 / 60.0, &cave);
            top = top.max(b.pos[1]);
        }
        assert!(top <= 3.0 - PLAYER_HEIGHT + 1e-3, "{top}");
        assert!(b.on_ground);
    }
}
