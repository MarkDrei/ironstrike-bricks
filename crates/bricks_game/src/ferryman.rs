//! The ferryman: rises from the river at dusk, greets the player and says more when tapped; at dawn he drives away
//! and fades. What he
//! says and where he waits is in `bricks_world::story`. In the worlds below he looks gloomy.

use bevy::camera::visibility::VisibilityRange;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bricks_world::Generator;
use bricks_world::showcase::SHOWCASE;
use bricks_world::sound::Sound;
use bricks_world::story::{DEBT, DEEP_TALKS, ferryman_place, text};

use crate::beasts::{Rig, SkinMaterial};
use crate::config::Settings;
use crate::inventory::Bag;
use crate::player::{MainCamera, Mode, Player};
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
/// How long he is seen driving away, and the first part of it without fading.
const LEAVE_SECONDS: f32 = 8.0;
const CLEAR_SECONDS: f32 = 2.0;
/// Metres per second.
const SPEED: f32 = 3.5;
const LUMENS: f32 = 160_000.0;

#[derive(Resource, Default)]
pub struct Ferryman {
    /// Where he stands, once he is all there.
    at: Option<Vec3>,
    /// The player tapped him.
    pub asked: bool,
    /// How many lines his mirror image below has said; not saved, he just begins again.
    said: usize,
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
pub struct Barge {
    below: bool,
    figure: Entity,
    glass: Entity,
    light: Entity,
    chest: Entity,
    head: Entity,
}
#[derive(Component)]
struct Speech;

/// On his way along the river: with the current (1) or against it (-1).
struct Leaving {
    at: Vec2,
    way: f32,
    age: f32,
}

/// Which way the river goes on from here, a bit towards its middle when the bank is close.
fn course(world: &Generator, at: Vec2, way: f32) -> Vec2 {
    let [x, z] = [at.x, at.y].map(|v| v.floor() as i32);
    let shore = |dx, dz| world.shore(x + dx, z + dz);
    let outwards = Vec2::new(shore(-2, 0) - shore(2, 0), shore(0, -2) - shore(0, 2)).normalize_or_zero();
    let close = ((shore(0, 0) + 7.0) / 4.0).clamp(0.0, 1.0);
    (Vec2::from(world.current(x, z)).normalize_or_zero() * way + outwards * close).normalize_or_zero()
}

/// Lets the engine draw something at this distance with a grid of holes, up to nothing at all (`gone` = 1).
fn faded(far: f32, gone: f32) -> VisibilityRange {
    const WIDTH: f32 = 8.0;
    let from = if gone > 0.0 { far - gone * WIDTH } else { 1e4 };
    VisibilityRange { end_margin: from..from + WIDTH, ..VisibilityRange::abrupt(from.min(0.0), 0.0) }
}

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
        let glass = (
            Mesh3d(glass.clone()),
            MeshMaterial3d(light),
            Transform::from_translation(shapes::LANTERN),
            NotShadowCaster,
            faded(0.0, 0.0),
        );
        let light = (
            PointLight { color, intensity: LUMENS, range: 22.0, radius: 0.1, ..default() },
            Transform::from_translation(shapes::LANTERN - Vec3::Y * 0.36),
        );
        let (glass, light) = (commands.spawn(glass).id(), commands.spawn(light).id());
        commands
            .spawn((
                Mesh3d(hull.clone()),
                MeshMaterial3d(wood.0.clone()),
                Transform::default(),
                Visibility::Hidden,
                faded(0.0, 0.0),
                Barge { below, figure, glass, light, chest: joints[1], head: joints[2] },
            ))
            .add_children(&[figure, glass, light]);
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

/// Comes up at dusk. At dawn he drives off along the river, away from the player, and fades.
fn appear(
    clock: Res<SimClock>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    player: Res<Player>,
    mut ferryman: ResMut<Ferryman>,
    mut sounds: ResMut<Sounds>,
    mut barges: Query<(Entity, &Barge, &mut Transform, &mut Visibility)>,
    mut joints: Query<&mut Transform, Without<Barge>>,
    camera: Single<&GlobalTransform, With<MainCamera>>,
    mut ranges: Query<&mut VisibilityRange>,
    mut lights: Query<&mut PointLight>,
    mut tags: Query<&mut MeshTag>,
    mut place: Local<Option<[f32; 2]>>,
    mut risen: Local<f32>,
    mut leaving: Local<Option<Leaving>>,
) {
    let world = &blocks.0.generator;
    let comes = tale.story.ferryman() && world.world != SHOWCASE;
    for (_, barge, _, mut visible) in &mut barges {
        let here = comes && *risen > 0.0 && barge.below == (world.world < 0);
        visible.set_if_neq(if here { Visibility::Inherited } else { Visibility::Hidden });
    }
    if !comes {
        *risen = 0.0;
        *leaving = None;
        ferryman.at = None;
        return;
    }
    let [x, z] = *place.get_or_insert_with(|| ferryman_place(&Generator::new(world.seed, 0)));
    let to = Vec3::from(player.body.pos) - Vec3::new(x, 0.0, z);
    let dark = sun_direction(day.hours).y < 0.15;
    if dark && *risen == 0.0 && clock.dt > 0.0 {
        sounds.play_as(Sound::Splash, (1.0 - to.length() / 40.0).max(0.0), 0.6);
    }
    if dark || *risen > 0.0 {
        *risen = (*risen + clock.dt / RISE_SECONDS).min(1.0);
    }
    let flow =
        |at: Vec2| Vec2::from(world.current(at.x.floor() as i32, at.y.floor() as i32)).normalize_or_zero();
    // He finishes his words first.
    if !dark && *risen == 1.0 && leaving.is_none() && !tale.speaking {
        let at = Vec2::new(x, z);
        let way = if flow(at).dot(to.xz()) > 0.0 { -1.0 } else { 1.0 };
        *leaving = Some(Leaving { at, way, age: 0.0 });
    }
    let mut gone = 0.0;
    if let Some(l) = &mut *leaving {
        // The pole dips in every two seconds.
        if (l.age / 2.0).ceil() != ((l.age + clock.dt) / 2.0).ceil() {
            sounds.play_as(Sound::Row, (1.0 - to.length() / 40.0).max(0.0), 0.7);
        }
        l.age += clock.dt;
        l.at += course(world, l.at, l.way) * SPEED * (l.age / 2.5).min(1.0) * clock.dt;
        gone = ((l.age - CLEAR_SECONDS) / (LEAVE_SECONDS - CLEAR_SECONDS)).clamp(0.0, 1.0);
    }

    let Some((hull, barge, mut tf, _)) = barges.iter_mut().find(|b| b.1.below == (world.world < 0)) else {
        return;
    };
    let (t, left) = (clock.seconds, (1.0 - *risen).powi(2));
    let wait = Vec2::new(x, z);
    let (at, bow) = leaving.as_ref().map_or((wait, -flow(wait)), |l| (l.at, course(world, l.at, l.way)));
    tf.translation = Vec3::new(at.x, (t * 1.1).sin() * 0.03 - DEPTH * left, at.y);
    // The bow points against the current, or to where he drives; it comes up first.
    let yaw = (-bow.x).atan2(-bow.y);
    let turned = Quat::from_euler(EulerRot::YXZ, yaw, 0.35 * left, (t * 0.8).sin() * 0.02);
    let turn = if leaving.is_some() { (clock.dt * 1.5).min(1.0) } else { 1.0 };
    tf.rotation = tf.rotation.slerp(turned, turn);

    let eye = camera.translation();
    for (part, at) in [(hull, tf.translation), (barge.glass, tf.transform_point(shapes::LANTERN))] {
        if let Ok(mut range) = ranges.get_mut(part) {
            range.set_if_neq(faded(eye.distance(at), gone));
        }
    }
    if let Ok(mut light) = lights.get_mut(barge.light) {
        light.intensity = LUMENS * (1.0 - gone);
    }
    if let Ok(mut tag) = tags.get_mut(barge.figure) {
        tag.value = ((gone * 255.0) as u32) << 16;
    }
    if gone == 1.0 {
        *risen = 0.0;
        *leaving = None;
    }

    // He slowly turns to whoever is near, the head first; on his way he looks ahead.
    let look = if leaving.is_none() && to.length() < REACH * 2.0 { (-to.x).atan2(-to.z) - yaw } else { 0.0 };
    let Ok(mut figure) = joints.get_mut(barge.figure) else { return };
    figure.rotation = figure.rotation.slerp(Quat::from_rotation_y(look), (clock.dt * 0.8).min(1.0));
    let rest = (figure.rotation.inverse() * Quat::from_rotation_y(look)).to_euler(EulerRot::YXZ).0;
    ferryman.at = (*risen == 1.0 && leaving.is_none()).then_some(tf.transform_point(figure.translation));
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
    let dark = blocks.0.generator.world < 0;
    if near && !tale.open() && (asked || if dark { ferryman.said == 0 } else { tale.story.talks == 0 }) {
        let (id, takes) = if dark {
            ferryman.said += 1;
            (DEEP_TALKS[(ferryman.said - 1) % DEEP_TALKS.len()], 0)
        } else {
            tale.story.listen(bag.items.count(DEBT.0))
        };
        if takes > 0 {
            bag.items.remove(DEBT.0, takes);
        }
        voice.say(id);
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
