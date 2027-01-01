//! Gloved hands and arms of the player around the tool and the shield (user wish 2027-01-01: no skin is seen).

use std::f32::consts::{PI, TAU};

use bevy::camera::visibility::NoFrustumCulling;
use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;

use crate::beasts::{BeastParts, Rig};
use crate::guard::Arm;
use crate::hand::Hand;
use crate::player::MainCamera;

/// As in `examples/creatures/hands.rs`: the wrist beside the handle, and from there to the elbow.
const WRIST: Vec3 = Vec3::new(0.03, -0.047, 0.066);
const FOREARM: Vec3 = Vec3::new(0.06, -0.62, 0.78);

/// Of the wrist, in radians.
pub const MOST_BEND: f32 = 0.3;

/// A hand with its forearm: -1 left, 1 right; the joints of both.
#[derive(Component)]
pub struct Limb {
    pub side: f32,
    pub joints: [Entity; 2],
}

pub struct ArmsPlugin;

impl Plugin for ArmsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(PostStartup, spawn).add_systems(PostUpdate, pose.before(TransformSystems::Propagate));
    }
}

fn spawn(
    mut commands: Commands,
    parts: Res<BeastParts>,
    camera: Single<Entity, With<MainCamera>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let (left, right) =
        (include_bytes!("../creatures/hand_grip_l.bin"), include_bytes!("../creatures/hand_grip_r.bin"));
    for (side, file) in [(-1.0, &left[..]), (1.0, &right[..])] {
        let rig = Rig::new(file, &mut meshes, &mut bindposes);
        let body = (Transform::default(), Visibility::Hidden, NotShadowCaster, NoFrustumCulling);
        let root = commands.spawn((body, ChildOf(*camera))).id();
        let joints = rig.dress(&mut commands, root, &parts.skin);
        commands.entity(root).insert(Limb { side, joints: [joints[0], joints[1]] });
    }
}

fn pose(
    hand: Single<(&Transform, &Visibility), With<Hand>>,
    shield: Single<(&Transform, &Visibility), (With<Arm>, Without<Hand>)>,
    mut limbs: Query<(&Limb, &mut Visibility), (Without<Hand>, Without<Arm>)>,
    mut joints: Query<&mut Transform, (Without<Hand>, Without<Arm>)>,
) {
    for (&Limb { side, joints: both }, mut seen) in &mut limbs {
        let (&held, &there) = if side < 0.0 { *shield } else { *hand };
        seen.set_if_neq(there);
        if there == Visibility::Hidden {
            continue;
        }
        let mirror = Vec3::new(side, 1.0, 1.0);
        let (wrist, forearm) = (WRIST * mirror, (FOREARM * mirror).normalize());
        let mut at = held;
        // The elbow follows the hand a little.
        let elbow = Vec3::new(0.36 * side + 0.3 * at.translation.x, -0.66 + 0.2 * at.translation.y, 0.05);
        let to = |at: &Transform| (elbow - at.transform_point(wrist)).normalize();
        // The handle is round: the hand turns around it until the arm lies straight behind it.
        let d = at.rotation.inverse() * to(&at);
        let much = d.xz().length().min(0.5) * 2.0;
        let turn = (d.xz().to_angle() - forearm.xz().to_angle() + PI).rem_euclid(TAU) - PI;
        at.rotation *= Quat::from_rotation_y(-(turn * much).clamp(-1.2, 1.2));
        // A wrist bends only so far; then the elbow gives way.
        let bend = Quat::from_rotation_arc(at.rotation * forearm, to(&at));
        let much = (MOST_BEND / bend.angle_between(Quat::IDENTITY).max(1e-4)).min(1.0);
        let turn = Quat::IDENTITY.slerp(bend, much) * at.rotation;
        if let Ok([mut palm, mut arm]) = joints.get_many_mut(both) {
            *palm = at;
            *arm = Transform::from_translation(at.transform_point(wrist)).with_rotation(turn);
        }
    }
}
