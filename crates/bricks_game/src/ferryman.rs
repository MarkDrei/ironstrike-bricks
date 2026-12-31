//! The ferryman: rises from the river at dusk, greets the player and says more when tapped. What he
//! says and where he waits is in `bricks_world::story`. In the worlds below he looks gloomy.

use bevy::light::NotShadowCaster;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bricks_world::Generator;
use bricks_world::console::below;
use bricks_world::showcase::SHOWCASE;
use bricks_world::sound::Sound;
use bricks_world::story::{DEBT, ferryman_place, text};

use crate::beasts::{Rig, SkinMaterial};
use crate::config::Settings;
use crate::inventory::Bag;
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::shapes::{self, Wood};
use crate::sky::{DayTime, sun_direction};
use crate::sound::Sounds;
use crate::style::{DIM, GOLD, TEXT, panel, text as label};
use crate::testhook::SimClock;
use crate::touch::TouchState;
use crate::voice::Voice;
use crate::world::Blocks;

/// He greets and answers from this far away.
const REACH: f32 = 9.0;
const RISE_SECONDS: f32 = 4.0;
/// Starts this deep under the water.
const DEPTH: f32 = 3.2;

#[derive(Resource, Default)]
pub struct Ferryman {
    /// Where he stands, once he is all there.
    at: Option<Vec3>,
    /// The player tapped him.
    pub asked: bool,
}

impl Ferryman {
    /// Whether a look or tap in this direction means him.
    pub fn is_aimed(&self, from: Vec3, dir: Vec3) -> bool {
        self.at.is_some_and(|at| {
            let (to, flat) = (at - from, dir.xz().length_squared().max(1e-4));
            let far = to.xz().dot(dir.xz()) / flat;
            let p = from + dir * far;
            (0.0..REACH).contains(&far) && p.xz().distance(at.xz()) < 0.8 && (-0.2..2.3).contains(&p.y)
        })
    }
}

/// His boat; there is one for the worlds below and one for all others.
#[derive(Component)]
struct Barge {
    below: bool,
    figure: Entity,
    chest: Entity,
    head: Entity,
}
#[derive(Component)]
struct Speech;

pub struct FerrymanPlugin;

impl Plugin for FerrymanPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Ferryman>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (appear, talk).chain().after(crate::player::move_player));
    }
}

fn spawn(
    mut commands: Commands,
    wood: Res<Wood>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
) {
    let skin = skins.add(SkinMaterial::default());
    let hull = meshes.add(shapes::boat());
    let glass = meshes.add(shapes::lantern_glass());
    let friendly = &include_bytes!("../creatures/ferryman.bin")[..];
    let dark = &include_bytes!("../creatures/ferryman_dark.bin")[..];
    // Warm light at home, a cold one in the worlds below.
    let looks = [
        (false, friendly, LinearRgba::rgb(12.0, 7.0, 2.6), Color::srgb(1.0, 0.8, 0.55)),
        (true, dark, LinearRgba::rgb(2.0, 11.0, 9.0), Color::srgb(0.45, 0.95, 0.85)),
    ];
    for (below, file, emissive, color) in looks {
        let figure = commands.spawn((Transform::from_xyz(0.0, 0.0, 0.25), Visibility::Inherited)).id();
        let joints = Rig::new(file, &mut meshes, &mut bindposes).dress(&mut commands, figure, &skin);
        let light = materials.add(StandardMaterial { base_color: Color::BLACK, emissive, ..default() });
        commands
            .spawn((
                Mesh3d(hull.clone()),
                MeshMaterial3d(wood.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                Barge { below, figure, chest: joints[1], head: joints[2] },
            ))
            .add_child(figure)
            .with_children(|hull| {
                hull.spawn((
                    Mesh3d(glass.clone()),
                    MeshMaterial3d(light),
                    Transform::from_translation(shapes::LANTERN),
                    NotShadowCaster,
                ));
                hull.spawn((
                    PointLight { color, intensity: 160_000.0, range: 22.0, radius: 0.1, ..default() },
                    Transform::from_translation(shapes::LANTERN - Vec3::Y * 0.36),
                ));
            });
    }
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            // Below the compass: his boat stays in sight.
            top: Val::Px(62.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Speech,
    ));
}

/// Comes up at dusk and goes down at dawn.
fn appear(
    clock: Res<SimClock>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    player: Res<Player>,
    mut ferryman: ResMut<Ferryman>,
    mut sounds: ResMut<Sounds>,
    mut barges: Query<(&Barge, &mut Transform, &mut Visibility)>,
    mut joints: Query<&mut Transform, Without<Barge>>,
    mut place: Local<Option<[f32; 2]>>,
    mut risen: Local<f32>,
) {
    let world = &blocks.0.generator;
    let comes = tale.story.ferryman() && world.world != SHOWCASE;
    for (barge, _, mut visible) in &mut barges {
        let here = comes && *risen > 0.0 && barge.below == (world.world < 0);
        visible.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !comes {
        *risen = 0.0;
        ferryman.at = None;
        return;
    }
    let [x, z] = *place.get_or_insert_with(|| ferryman_place(&Generator::new(world.seed, 0)));
    let to = Vec3::from(player.body.pos) - Vec3::new(x, 0.0, z);
    let dark = sun_direction(day.hours).y < 0.15;
    if dark && *risen == 0.0 && clock.dt > 0.0 {
        sounds.play_as(Sound::Splash, (1.0 - to.length() / 40.0).max(0.0), 0.6);
    }
    let step = clock.dt / RISE_SECONDS;
    *risen = (*risen + if dark { step } else { -step }).clamp(0.0, 1.0);

    let Some((barge, mut tf, _)) = barges.iter_mut().find(|b| b.0.below == (world.world < 0)) else {
        return;
    };
    let (t, left) = (clock.seconds, (1.0 - *risen).powi(2));
    tf.translation = Vec3::new(x, (t * 1.1).sin() * 0.03 - DEPTH * left, z);
    // The bow points against the current; it comes up first.
    let [fx, fz] = world.current(x.floor() as i32, z.floor() as i32);
    let yaw = fx.atan2(fz);
    tf.rotation = Quat::from_euler(EulerRot::YXZ, yaw, 0.35 * left, (t * 0.8).sin() * 0.02);
    // He slowly turns to whoever is near, the head first.
    let look = if to.length() < REACH * 2.0 { (-to.x).atan2(-to.z) - yaw } else { 0.0 };
    let Ok(mut figure) = joints.get_mut(barge.figure) else { return };
    figure.rotation = figure.rotation.slerp(Quat::from_rotation_y(look), (clock.dt * 0.8).min(1.0));
    let rest = (figure.rotation.inverse() * Quat::from_rotation_y(look)).to_euler(EulerRot::YXZ).0;
    ferryman.at = (*risen == 1.0).then_some(tf.transform_point(figure.translation));
    // Breathes and leans on his pole.
    if let Ok(mut chest) = joints.get_mut(barge.chest) {
        chest.rotation = Quat::from_euler(
            EulerRot::YXZ,
            (t * 0.5).sin() * 0.05,
            (t * 0.8).sin() * 0.025 - 0.02,
            (t * 0.6).sin() * 0.03,
        );
        chest.scale = Vec3::new(1.0, 1.0, 1.0 + 0.012 * (t * 1.9).sin());
    }
    if let Ok(mut head) = joints.get_mut(barge.head) {
        let to = Quat::from_euler(
            EulerRot::YXZ,
            rest.clamp(-0.9, 0.9) + (t * 0.37).sin() * 0.06,
            (t * 0.9).sin() * 0.03,
            0.0,
        );
        head.rotation = head.rotation.slerp(to, (clock.dt * 4.0).min(1.0));
    }
}

/// Greets by himself, everything else after a tap. The words stay on the screen while he speaks.
fn talk(
    mut commands: Commands,
    clock: Res<SimClock>,
    settings: Res<Settings>,
    blocks: Res<Blocks>,
    touch: Res<TouchState>,
    player: Res<Player>,
    mut ferryman: ResMut<Ferryman>,
    mut tale: ResMut<Tale>,
    mut bag: ResMut<Bag>,
    mut voice: ResMut<Voice>,
    speech: Single<(Entity, &mut Visibility), With<Speech>>,
    mut until: Local<f32>,
) {
    let (speech, mut visible) = speech.into_inner();
    let near = ferryman.at.is_some_and(|at| at.distance(player.body.pos.into()) < REACH)
        && player.mode != Mode::Fly
        && !settings.orbit_view;
    let asked = std::mem::take(&mut ferryman.asked);
    if near && !tale.open() && (asked || tale.story.talks == 0) {
        let (id, takes) = tale.story.listen(bag.items.count(DEBT.0));
        if takes > 0 {
            bag.items.remove(DEBT.0, takes);
        }
        let dark = blocks.0.generator.world < 0;
        voice.say(if dark { below(id) } else { id });
        let words = text(id);
        // Longer than the recordings; below he speaks more slowly.
        *until = clock.seconds + (3.0 + words.len() as f32 / 16.0) * if dark { 1.5 } else { 1.0 };
        let sheet = Node {
            max_width: Val::Px(460.0),
            width: Val::Vw(50.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(3.0),
            padding: UiRect::axes(Val::Px(16.0), Val::Px(10.0)),
            ..default()
        };
        let more = if touch.seen { "Fährmann antippen: weiter" } else { "Rechtsklick auf ihn: weiter" };
        commands.entity(speech).despawn_children().with_children(|root| {
            root.spawn(panel(sheet)).with_children(|p| {
                p.spawn(label("Fährmann", 13.0, GOLD));
                p.spawn(label(words, 16.0, TEXT));
                p.spawn(label(more, 11.0, DIM));
            });
        });
    }
    let show = clock.seconds < *until && !tale.open();
    tale.speaking = clock.seconds < *until;
    visible.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
}
