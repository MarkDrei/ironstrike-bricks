//! The trees that bring the sky back to the worlds below: night-blue, with hanging branches full of stars (chosen by
//! the user from three drafts, 2026-12-30). What they do is in `bricks_world::peace`.

use std::f32::consts::{PI, TAU};

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bricks_world::noise::hash2;

use crate::player::MainCamera;
use crate::shadows::ONLY_SHADOW;
use crate::shapes::{Shape, Wood, curve};
use crate::world::Blocks;

/// From these distances on a tree is drawn with fewer leaves.
const COARSE: [f32; 2] = [22.0, 50.0];
/// So many of the nearest trees shine on what is around them, up to this distance.
const LIGHTS: usize = 2;
const LIGHT_REACH: f32 = 40.0;

const BARK: [Vec3; 2] = [Vec3::new(0.3, 0.3, 0.52), Vec3::new(0.16, 0.15, 0.32)];
const LEAVES: [Vec3; 3] = [Vec3::new(0.12, 0.25, 0.7), Vec3::new(0.2, 0.5, 0.9), Vec3::new(0.5, 0.85, 1.0)];

pub struct SkytreePlugin;

impl Plugin for SkytreePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, show);
    }
}

/// Bark, leaves and stars of every level, and one simple form for the shadow.
struct Look {
    levels: [[Handle<Mesh>; 3]; 3],
    materials: [Handle<StandardMaterial>; 3],
    shadow: Handle<Mesh>,
}

#[derive(Component)]
pub struct Tree {
    cell: [i32; 3],
    level: usize,
}

#[derive(Component)]
struct Part(usize);

#[derive(Component)]
struct Shine;

fn show(
    mut commands: Commands,
    blocks: Res<Blocks>,
    wood: Res<Wood>,
    camera: Single<&Transform, With<MainCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut trees: Query<(Entity, &mut Tree, &Children)>,
    mut parts: Query<(&Part, &mut Mesh3d)>,
    mut shines: Query<(&mut Transform, &mut Visibility), (With<Shine>, Without<MainCamera>)>,
    mut look: Local<Option<Look>>,
) {
    let there = &blocks.0.peace.trees;
    for (e, tree, _) in &trees {
        if !there.iter().any(|(cell, _)| *cell == tree.cell) {
            commands.entity(e).despawn();
        }
    }
    if there.is_empty() {
        shines.iter_mut().for_each(|(_, mut v)| _ = v.set_if_neq(Visibility::Hidden));
        return;
    }
    // Made when the first one is planted.
    let look = look.get_or_insert_with(|| {
        for _ in 0..LIGHTS {
            let color = Color::srgb(0.6, 0.8, 1.0);
            let light = PointLight { color, intensity: 260_000.0, range: 22.0, ..default() };
            commands.spawn((light, Transform::default(), Visibility::Hidden, Shine));
        }
        let mut glow = |emissive| {
            materials.add(StandardMaterial {
                emissive,
                perceptual_roughness: 0.8,
                reflectance: 0.2,
                double_sided: true,
                cull_mode: None,
                ..default()
            })
        };
        let [bark, leaves, _] = shapes(2);
        let mut shadow = bark;
        shadow.add(&leaves, Transform::IDENTITY);
        Look {
            levels: [0, 1, 2].map(|level| shapes(level).map(|s| meshes.add(s.build()))),
            materials: [
                wood.0.clone(),
                glow(LinearRgba::rgb(0.01, 0.05, 0.16)),
                glow(LinearRgba::rgb(5.0, 7.0, 10.0)),
            ],
            shadow: meshes.add(shadow.build()),
        }
    });
    let foot = |[x, y, z]: [i32; 3]| Vec3::new(x as f32 + 0.5, y as f32, z as f32 + 0.5);
    let far = |cell| camera.translation.distance(foot(cell) + Vec3::Y * 3.0);
    let level = |d: f32| COARSE.iter().filter(|c| d > **c).count();
    for &(cell, _) in there {
        let d = far(cell);
        if let Some((_, mut tree, children)) = trees.iter_mut().find(|(_, t, _)| t.cell == cell) {
            // The margin avoids switching back and forth.
            if level(d) < tree.level || level(d - 3.0) > tree.level {
                tree.level = level(d);
                for &child in children {
                    if let Ok((part, mut mesh)) = parts.get_mut(child) {
                        mesh.0 = look.levels[tree.level][part.0].clone();
                    }
                }
            }
            continue;
        }
        let r = hash2(0x7EE, cell[0], cell[2]);
        let at = Transform::from_translation(foot(cell))
            .with_rotation(Quat::from_rotation_y(r * TAU))
            .with_scale(Vec3::splat(0.9 + 0.2 * r));
        commands.spawn((at, Visibility::default(), Tree { cell, level: level(d) })).with_children(|tree| {
            for i in 0..3 {
                let mesh = Mesh3d(look.levels[level(d)][i].clone());
                tree.spawn((mesh, MeshMaterial3d(look.materials[i].clone()), NotShadowCaster, Part(i)));
            }
            tree.spawn((Mesh3d(look.shadow.clone()), MeshMaterial3d(wood.0.clone()), ONLY_SHADOW));
        });
    }
    let mut near: Vec<_> = there.iter().map(|t| t.0).filter(|c| far(*c) < LIGHT_REACH).collect();
    near.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
    for (i, (mut tf, mut visible)) in shines.iter_mut().enumerate() {
        let cell = near.get(i);
        visible.set_if_neq(if cell.is_some() { Visibility::Inherited } else { Visibility::Hidden });
        if let Some(&cell) = cell {
            tf.set_if_neq(Transform::from_translation(foot(cell) + Vec3::new(0.0, 3.0, 1.6)));
        }
    }
}

fn mix(a: Vec3, b: Vec3, t: f32) -> Color {
    let c = a.lerp(b, t.clamp(0.0, 1.0));
    Color::srgb(c.x, c.y, c.z)
}

/// A pointed leaf at `at` that lies across `n`; `rows` of points along it.
fn leaf(s: &mut Shape, rows: usize, at: Vec3, n: Vec3, [long, wide]: [f32; 2], spin: f32) {
    let turn = Quat::from_rotation_arc(Vec3::Y, n) * Quat::from_rotation_y(spin);
    s.grid(rows, 2, |i, j| {
        let t = i as f32 / (rows - 1) as f32;
        // With two rows it is a narrow strip.
        let half = if rows > 2 { wide * (t * PI * 0.9 + 0.15).sin() } else { wide * (0.8 - 0.5 * t) };
        let p = Vec3::new(half * (j as f32 * 2.0 - 1.0), 0.25 * long * (t * 2.6).sin(), long * (t - 0.3));
        (at + turn * p, n)
    });
}

fn star(s: &mut Shape, at: Vec3, size: f32, turn: f32) {
    let turn = Quat::from_rotation_y(PI / 2.0 - turn);
    for side in [-1.0, 1.0] {
        s.grid(2, 11, |i, j| {
            let a = j as f32 * TAU / 10.0;
            let far = if i == 0 { 0.0 } else { size * [1.0, 0.45][j % 2] };
            let deep = if i == 0 { side * size * 0.35 } else { 0.0 };
            (at + turn * Vec3::new(a.sin() * far, a.cos() * far, deep), turn * Vec3::Z * side)
        });
    }
}

/// Bark, leaves and stars.
fn shapes(level: usize) -> [Shape; 3] {
    let r = |k: i32, i: i32| hash2(24, k, i);
    let mut bark = Shape::at_level(level);
    let [mut crown, mut stars] = [Shape::new(), Shape::new()];
    (crown.grain, stars.grain) = (false, false);
    stars.color = Color::srgb(1.0, 0.9, 0.6);

    // The trunk is a slow S, thick at the foot, with strands winding up; roots run out into the ground.
    let trunk = |t: f32| {
        Vec3::new(0.45 * (t * 3.4).sin(), 4.3 * t - 0.2, 0.3 * ((t * 2.6 + 0.8).sin() - 0.8f32.sin()))
    };
    let thick = |t: f32| 0.34 + 0.36 * (1.0 - t).powi(4) - 0.1 * t;
    bark.color = mix(BARK[0], BARK[1], 0.0);
    bark.tube(&curve(24, |t| (trunk(t), thick(t))));
    for i in 0..5 {
        bark.color = mix(BARK[0], BARK[1], 0.2 + 0.1 * i as f32);
        bark.tube(&curve(24, |t| {
            let (y, a) = (t * 0.95, i as f32 * TAU / 5.0 + t * 2.8);
            (trunk(y) + Vec3::new(a.cos(), 0.0, a.sin()) * (thick(y) - 0.04), 0.12 - 0.05 * t)
        }));
    }
    for i in 0..8 {
        let (a, far) = (i as f32 * TAU / 8.0 + 0.5 * r(1, i), 1.5 + 0.8 * r(2, i));
        bark.color = mix(BARK[0], BARK[1], r(3, i));
        bark.tube(&curve(12, |t| {
            let b = a + 0.5 * (t * 3.0).sin() * (r(4, i) - 0.5);
            let (out, up) = (0.35 + far * t, 0.55 * (1.0 - t).powi(3) - 0.12 * t + 0.02);
            (Vec3::new(b.cos() * out, up, b.sin() * out), 0.2 * (1.0 - 0.8 * t))
        }));
    }
    // Boughs, each with some clumps of leaves.
    let mut clumps: Vec<(Vec3, f32)> = Vec::new();
    for i in 0..8 {
        let (a, up) = (i as f32 * 2.4 + r(5, i), i as f32 / 7.0);
        let from = trunk(0.72 + 0.27 * up);
        let reach = 2.7 - 1.4 * up;
        let to = from + Vec3::new(a.cos() * reach, 1.4 + 2.1 * up, a.sin() * reach);
        bark.color = mix(BARK[0], BARK[1], 0.5 * r(6, i));
        bark.tube(&curve(12, |t| {
            (from.lerp(to, t) - Vec3::Y * 0.5 * (t * PI).sin() * (1.0 - up), 0.2 - 0.14 * t)
        }));
        clumps.push((to, 0.95 + 0.3 * r(7, i)));
        for k in 0..3 {
            let b = a + (k as f32 - 1.0) * 0.9;
            let aside = Vec3::new(b.cos(), 0.1 + 0.4 * (r(8 + k, i) - 0.5), b.sin());
            clumps.push((to + aside, 0.58 + 0.3 * r(12 + k, i)));
        }
        clumps.push((from.lerp(to, 0.6) + Vec3::Y * 0.5, 0.9));
    }
    let height = clumps.iter().map(|c| c.0.y).sum::<f32>() / clumps.len() as f32;
    let (fine, rows) = ([1.0, 0.35, 0.0][level], [3, 2, 2][level]);
    for (i, &(at, size)) in clumps.iter().enumerate() {
        let i = i as i32;
        // The dark inside of a clump is no leaf, or it would shine as a plain disc at night.
        let inside = if level == 2 { &mut crown } else { &mut bark };
        inside.color =
            if level == 2 { mix(LEAVES[0], LEAVES[1], 0.4) } else { mix(LEAVES[0] * 0.5, LEAVES[0], 0.4) };
        inside.blob(at, size * [0.78, 0.8, 1.0][level], [[8, 12], [6, 9], [5, 8]][level], 0.06);
        let count = (size * size * 90.0 * fine) as i32;
        for k in 0..count {
            // Evenly spread over a ball.
            let y = 1.0 - 2.0 * (k as f32 + 0.5) / count as f32;
            let (yaw, flat) = (k as f32 * 2.39996 + r(20, i) * 6.0, (1.0 - y * y).sqrt());
            let n = Vec3::new(yaw.cos() * flat, y, yaw.sin() * flat);
            let p = at + n * size * (0.88 + 0.14 * r(100 + i, k));
            // Those inside of another clump are never seen.
            if clumps.iter().enumerate().any(|(j, c)| j as i32 != i && c.0.distance(p) < c.1 * 0.8) {
                continue;
            }
            let shade = 0.9 + 0.8 * n.y + 0.2 * (p.y - height) + r(200 + i, k) - 0.5;
            crown.color = if shade < 1.0 {
                mix(LEAVES[0], LEAVES[1], shade)
            } else {
                mix(LEAVES[1], LEAVES[2], shade - 1.0)
            };
            let loose = Vec3::new(r(300 + i, k), r(400 + i, k), r(500 + i, k)) - 0.5;
            let n = (n + Vec3::Y * 0.25 + 0.5 * loose).normalize();
            let s = (0.95 + 0.5 * r(600 + i, k)) * if level == 1 { 1.6 } else { 1.0 };
            leaf(&mut crown, rows, p, n, [0.42 * s, 0.105 * s], r(700 + i, k) * TAU);
        }
        // Hanging branches, every second one with a star at its end.
        for k in 0..7 {
            let a = r(800 + i, k) * TAU;
            let out = Vec3::new(a.cos(), 0.0, a.sin());
            let top = at + (out - Vec3::Y * 0.35) * size * 0.85;
            // One can walk below them.
            let long = (2.2 * (0.5 + 0.7 * r(900 + i, k))).min(top.y - 2.1);
            if long < 0.3 || level > 0 && k % 2 == 1 {
                continue;
            }
            let step = [0.12, 0.24, 0.6][level];
            let count = (long / step) as i32;
            for m in 0..count {
                let t = m as f32 / count as f32;
                let p = top + out * 0.25 * (t * 2.0).sin() - Vec3::Y * long * t;
                crown.color = mix(LEAVES[1], LEAVES[2], t);
                let side = Vec3::new((m as f32 * 2.4).cos(), -0.4, (m as f32 * 2.4).sin()).normalize();
                leaf(&mut crown, 2, p, side, [step * 1.5 * (1.1 - 0.5 * t), 0.05 + 0.02 * level as f32], 0.0);
            }
            if k % 2 == 0 {
                star(&mut stars, top - Vec3::Y * (long + 0.12) + out * 0.22, 0.13, a);
            }
        }
    }
    [bark, crown, stars]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_trees_are_simple() {
        let [near, middle, far] =
            [0, 1, 2].map(|l| shapes(l).iter().map(|s| s.triangles().count()).sum::<usize>());
        assert!(near < 34_000 && middle < 14_000 && far < 7_500, "{near} {middle} {far}");
        // Nobody walks into a star.
        assert!(shapes(0)[2].triangles().all(|(t, _)| t.iter().all(|p| p.y > 1.8)));
    }
}
