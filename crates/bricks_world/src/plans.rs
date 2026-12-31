//! Finished buildings that are pulled up at once. All are drawn with their front to +z and their
//! corner at the origin, then turned to the viewer.

use crate::parts::{CELL, Choice, Kind, Layer, Part, Parts, STOREY, Slot, house, part, roof, toward};
use crate::round::{quarter, tower};
use crate::showcase::Site;

/// The building over the cells between two corners. Small areas grow to what it needs at least.
pub(crate) fn ready(
    choice: Choice,
    from: [i32; 3],
    to: [i32; 2],
    eye: [f32; 3],
    turn: u8,
) -> Vec<(Slot, Part)> {
    let from = [from[0], from[1], from[2]];
    let (a, eye) = ([from[0], from[2]], [eye[0], eye[2]]);
    let middle = |i: usize| (a[i] + to[i] + CELL) as f32 / 2.0;
    let size = |i: usize| ((to[i] - a[i]).abs() / CELL + 1) as f32;
    let front = toward([(eye[0] - middle(0)) / size(0), 0.0, (eye[1] - middle(1)) / size(1)]);
    let turns = (front + turn + 2) % 4;
    let least = match choice {
        Choice::Porch => [2, 3],
        Choice::Storeys => [4, 4],
        Choice::Terrace => [4, 3],
        _ => [5, 5],
    };
    // Along x and z of the world.
    let cells = [0, 1].map(|i| (size(i) as i32).max(least[(i + turns as usize) % 2]));
    let corner = [0, 1].map(|i| {
        // Away from the first corner, or else from the viewer.
        let onwards = if to[i] == a[i] { (a[i] + 1) as f32 > eye[i] } else { to[i] > a[i] };
        if onwards { a[i] } else { a[i] + CELL - cells[i] * CELL }
    });
    let [nx, nz] = if turns % 2 == 0 { cells } else { [cells[1], cells[0]] };

    let mut parts = Parts::default();
    let mut s = Site { parts: &mut parts, paint: 0 };
    match choice {
        Choice::Porch => porch(&mut s, nx, nz),
        Choice::Storeys => storeys(&mut s, nx, nz),
        Choice::Terrace => terrace(&mut s, nx, nz),
        _ => keep(&mut s, [0; 3], [nx, nz], 2, [3, 3, 4, 3]),
    }
    let mut list: Vec<_> = parts.0.into_iter().collect();
    let mut far = [nx * CELL, nz * CELL];
    for _ in 0..turns {
        // A quarter to the left around the origin, then back behind it.
        for (slot, part) in &mut list {
            (*slot, *part) = to_left(*slot, *part);
            slot.at[2] += far[0];
        }
        far = [far[1], far[0]];
    }
    for (slot, _) in &mut list {
        slot.at = [slot.at[0] + corner[0], slot.at[1] + from[1], slot.at[2] + corner[1]];
    }
    // From the ground up, for when the boards run out.
    list.sort_by_key(|(slot, _)| slot.at[1]);
    list
}

fn to_left(slot: Slot, p: Part) -> (Slot, Part) {
    let [x, y, z] = slot.at;
    let (at, layer) = match slot.layer {
        Layer::EdgeX => ([z, y, -x - CELL], Layer::EdgeZ),
        Layer::EdgeZ => ([z, y, -x], Layer::EdgeX),
        Layer::Corner => ([z, y, -x], Layer::Corner),
        inside => ([z, y, -x - CELL], inside),
    };
    // Straight floors and everything on edges have no direction.
    let turn = match p.kind {
        Kind::Floor => 0,
        Kind::Ridge => (p.turn + 1) % 2,
        _ if layer.is_edge() || layer == Layer::Corner => 0,
        _ => (p.turn + 1) % 4,
    };
    (Slot { at, layer }, Part { turn, ..p })
}

/// A house with a wooden porch in front of its door.
fn porch(s: &mut Site, nx: i32, nz: i32) {
    let (w, d) = (nx * CELL, (nz - 1) * CELL);
    s.all(house([0; 3], [w - CELL, d - CELL], [w as f32 / 2.0, 1.6, 9000.0]));
    s.floor([0, w], [d, d + CELL], 0);
    for x in (0..w).step_by(2).filter(|x| *x != nx / 2 * CELL) {
        s.put([x, 0, d + CELL], Layer::EdgeX, Kind::Railing, 0);
    }
    [0, w].into_iter().for_each(|x| s.put([x, 0, d], Layer::EdgeZ, Kind::Railing, 0));
}

/// Floor, walls and windows of a storey, its door in the second cell.
fn storey(s: &mut Site, [w, d]: [i32; 2], y: i32) {
    s.floor([0, w], [0, d], y);
    s.around([0, w], [0, d], y, |i| if i % 2 == 1 { Kind::Window } else { Kind::Wall });
    for (x, kind) in [(0, Kind::Window), (2, Kind::Door), (4, Kind::Window)] {
        s.put([x, y, d], Layer::EdgeX, kind, 0);
    }
}

/// Stairs along the back wall, where no window is, and railings around the hole above.
fn stairs(s: &mut Site, y: i32) {
    let up = y + STOREY;
    s.put([2, y, 0], Layer::EdgeX, Kind::Wall, 0);
    s.put([2, y, 0], Layer::Room, Kind::Stairs, 3);
    [2, 4].into_iter().for_each(|x| s.put([x, up, 2], Layer::EdgeX, Kind::Railing, 0));
    s.put([2, up, 0], Layer::EdgeZ, Kind::Railing, 0);
}

/// Two storeys with a balcony above the porch.
fn storeys(s: &mut Site, nx: i32, nz: i32) {
    let (w, d, up) = (nx * CELL, (nz - 1) * CELL, STOREY);
    for y in [0, up] {
        storey(s, [w, d], y);
        s.floor([0, w], [d, d + CELL], y);
        // The way to the front door stays free.
        for x in (0..w).step_by(2).filter(|x| y == up || *x != 2) {
            s.put([x, y, d + CELL], Layer::EdgeX, Kind::Railing, 0);
        }
    }
    [0, w].into_iter().for_each(|x| s.put([x, up, d], Layer::EdgeZ, Kind::Railing, 0));
    stairs(s, 0);
    s.all(roof([(0, w), (0, d)], 2 * STOREY));
}

/// A flat roof to sit on.
fn terrace(s: &mut Site, nx: i32, nz: i32) {
    let (w, d) = (nx * CELL, nz * CELL);
    storey(s, [w, d], 0);
    s.floor([0, w], [0, d], STOREY);
    s.around([0, w], [0, d], STOREY, |_| Kind::Railing);
    stairs(s, 0);
}

/// The main building of a castle: battlements on the roof and a round tower at every corner, with the
/// storeys of `heights` (front left and right, back left and right).
pub(crate) fn keep(s: &mut Site, [x0, y0, z0]: [i32; 3], [nx, nz]: [i32; 2], levels: i32, heights: [i32; 4]) {
    let (x1, z1, top) = (x0 + nx * CELL, z0 + nz * CELL, y0 + levels * STOREY);
    for level in 0..=levels {
        let y = y0 + level * STOREY;
        s.floor([x0, x1], [z0, z1], y);
        // The corners belong to the towers. In front are doors and slim towers instead of windows.
        let pick = |i: i32| if i % 2 == 1 { Kind::Window } else { Kind::Wall };
        let kind = |k| if level == levels { Kind::Crenel } else { k };
        for i in 1..nx - 1 {
            let gate = level == 0 && (2 * i + 1 - nx).abs() <= 1;
            let x = x0 + i * CELL;
            s.put([x, y, z0], Layer::EdgeX, kind(pick(i)), 0);
            s.put([x, y, z1], Layer::EdgeX, kind(if gate { Kind::Door } else { Kind::Wall }), 0);
        }
        for i in 1..nz - 1 {
            [x0, x1].into_iter().for_each(|x| s.put([x, y, z0 + i * CELL], Layer::EdgeZ, kind(pick(i)), 0));
        }
    }
    // Stairs to and fro in the middle of the room, one above the other, with railings around the holes.
    for level in 0..levels {
        let y = y0 + level * STOREY;
        let (x, z, turn) = if level % 2 == 0 { (x0 + 2, z0 + 4, 0) } else { (x0 + 4, z0 + 2, 2) };
        s.put([x, y, z], Layer::Room, Kind::Stairs, turn);
        let up = y + STOREY;
        s.put([x, up, if turn == 0 { z0 + 6 } else { z0 + 2 }], Layer::EdgeX, Kind::Railing, 0);
        for z in [z0 + 2, z0 + 4] {
            s.put([if turn == 0 { x0 + 2 } else { x0 + 6 }, up, z], Layer::EdgeZ, Kind::Railing, 0);
            if up == top {
                s.put([x0 + 4, up, z], Layer::EdgeZ, Kind::Railing, 0);
            }
        }
    }
    // Towers at the corners are open to the keep and to its roof; above that stairs lead on.
    let corners = [([x0, z1], 0), ([x1, z1], 1), ([x0, z0], 3), ([x1, z0], 2)];
    for (([cx, cz], inner), storeys) in corners.into_iter().zip(heights) {
        let open = |s: &Slot| {
            s.at[1] <= top && [s.at[0], s.at[2]] == [0, 2].map(|a| quarter([cx, y0, cz], inner)[a])
        };
        let mut list = tower([cx, y0, cz], storeys, inner);
        list.retain(|(slot, p)| if p.kind == Kind::Spiral { slot.at[1] >= top } else { !open(slot) });
        for (slot, p) in list.iter_mut().filter(|(slot, _)| slot.at[1] < top && slot.layer == Layer::Arc) {
            let level = (slot.at[1] - y0) / STOREY;
            p.kind = if (p.turn as i32 + level) % 2 == 0 { Kind::RoundWindow } else { Kind::RoundWall };
        }
        s.all(list);
        for turn in (0..4).filter(|t| *t != inner) {
            for level in 1..=levels {
                let at = quarter([cx, y0 + level * STOREY, cz], turn);
                s.put(at, Layer::Flat, Kind::RoundFloor, turn);
            }
        }
    }
}

/// A tower to look out from: battlements instead of the roof.
pub(crate) fn lookout(c: [i32; 3], storeys: i32, front: u8) -> Vec<(Slot, Part)> {
    let top = c[1] + storeys * STOREY;
    let mut list = tower(c, storeys + 1, front);
    list.retain(|(s, p)| s.at[1] < top || s.at[1] == top && p.kind == Kind::RoundFloor);
    list.extend((0..4).map(|turn| {
        (
            Slot { at: quarter([c[0], top, c[2]], turn), layer: Layer::Arc },
            Part { turn, ..part(Kind::Crenel) },
        )
    }));
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parts::Look;
    use crate::showcase::{GROUND, SHOWCASE};
    use crate::{Generator, World};

    const ALL: [Choice; 4] = [Choice::Porch, Choice::Storeys, Choice::Terrace, Choice::Castle];

    #[test]
    fn four_turns_change_nothing() {
        for choice in ALL {
            for (slot, part) in ready(choice, [0; 3], [0, 0], [1.0, 1.6, 90.0], 0) {
                let round = (0..4).fold((slot, part), |(s, p), _| to_left(s, p));
                assert_eq!(round, (slot, part));
            }
        }
    }

    #[test]
    fn the_player_can_turn_them() {
        let (eye, ground) = ([1.0, 1.6, 4.0], 3.4);
        let dir = [0.0, -1.6 / ground, -3.0 / ground];
        let all = [Choice::House, Choice::Tower, Choice::Lookout].into_iter().chain(ALL);
        for choice in all.chain([Choice::Part(Kind::Stairs)]) {
            assert!(choice.turns());
            let plans = [0, 1, 2, 3].map(|turn| {
                let look = Look { eye, dir, ground: Some(ground), paint: 0, turn };
                let parts = Parts::default();
                let mut list = parts.plan(choice, &parts.start(choice, &look).expect("a place"), &look);
                list.sort_by_key(|(slot, _)| *slot);
                list
            });
            for (i, a) in plans.iter().enumerate() {
                assert!(!a.is_empty() && plans[..i].iter().all(|b| b != a), "{choice:?} {i}");
            }
        }
    }

    /// Every finished building is a house that only needs a bed and a light, from whatever side it is
    /// pulled up and however large.
    #[test]
    fn residents_could_move_in() {
        for choice in ALL {
            for (eye, to) in [
                ([1.0, 40.0], [0, 0]),
                ([40.0, 1.0], [0, 0]),
                ([1.0, -40.0], [6, 10]),
                ([-40.0, 1.0], [-12, -10]),
            ] {
                let mut w = World::new(Generator::new(1, SHOWCASE));
                (-2..3).for_each(|x| (-2..3).for_each(|z| w.load([x, z])));
                let list = ready(choice, [0, GROUND, 0], to, [eye[0], 5.0, eye[1]], 0);
                let mut slots: Vec<_> = list.iter().map(|(s, _)| *s).collect();
                slots.dedup();
                assert_eq!(slots.len(), list.len(), "one part in every place");
                let cost: u32 = list.iter().map(|(_, p)| p.kind.cost()).sum();
                assert!(cost < 1500, "{choice:?}: {cost}");
                w.parts_mut().build(&list);
                // Behind a door, towards the middle of the building.
                let middle = [0, 2].map(|a| {
                    let all = || list.iter().map(move |(s, _)| s.at[a]);
                    (all().min().unwrap() + all().max().unwrap()) as f32 / 2.0
                });
                let (door, _) =
                    list.iter().find(|(s, p)| p.kind == Kind::Door && s.at[1] == GROUND).expect("a door");
                let [x, y, z] = door.at.map(|v| v as f32);
                // The front faces the viewer.
                let feet = if door.layer == Layer::EdgeX {
                    assert!((eye[1] - z).abs() > 20.0, "{choice:?} {eye:?}: {door:?}");
                    [x + 1.0, y + 0.2, z + (middle[1] - z).signum() * 0.8]
                } else {
                    assert!((eye[0] - x).abs() > 20.0, "{choice:?} {eye:?}: {door:?}");
                    [x + (middle[0] - x).signum() * 0.8, y + 0.2, z + 1.0]
                };
                let home = w.home(feet, &[]).expect("a house");
                assert_eq!(home.text().split("es fehlt: ").nth(1), Some("Bett, Licht"), "{choice:?} {eye:?}");
                assert!(home.area >= 12.0);
            }
        }
    }

    #[test]
    fn a_lookout_is_open_at_the_top() {
        let list = lookout([0; 3], 3, 0);
        let count = |k: Kind| list.iter().filter(|(_, p)| p.kind == k).count();
        assert_eq!([Kind::Crenel, Kind::Cone, Kind::Spiral, Kind::RoundDoor].map(count), [4, 0, 3, 1]);
    }
}
