//! Residents in the game: they move in, stroll through their room and talk. Who comes, their wishes
//! and texts are in `bricks_world::residents`.

use std::collections::{HashMap, VecDeque};

use bevy::mesh::skinning::SkinnedMeshInverseBindposes;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};
use bricks_world::hunt::{self, MAGGOTS};
use bricks_world::iron::STILL;
use bricks_world::knut;
use bricks_world::korbin;
use bricks_world::noise::hash2;
use bricks_world::parts::Aabb;
use bricks_world::residents::{GIFT, Place, Resident, STAYS, Who, feet, newcomer, returns, trade};
use bricks_world::showcase::SHOWCASE;
use bricks_world::sound::Sound;
use bricks_world::story::{
    Deed, GLASS_ASKED, HEARTS, HEARTS_ASKED, HIDING, ORE, ORE_ASKED, RESCUE, SILVER, SINGING,
};
use bricks_world::wreck::{BOARD_SPACE, DEEP, SHIP};
use bricks_world::{Block, Item};

use crate::beasts::{Rig, SkinMaterial};
use crate::console::Console;
use crate::guests::Evening;
use crate::inventory::Bag;
use crate::player::Player;
use crate::quests::Tale;
use crate::save::Loaded;
use crate::sky::DayTime;
use crate::sound::Sounds;
use crate::style::{GOLD, INK, TEXT, panel, pill, text as label};
use crate::testhook::SimClock;
use crate::ui::{Clickable, UiClick, capture, release};
use crate::voice::Voice;
use crate::world::Blocks;

/// One home is looked at this often, and only if something was built.
const LOOK_SECONDS: f32 = 0.5;
const STROLL_SPEED: f32 = 0.9;
/// On the way to the fire.
const HIKE_SPEED: f32 = 1.9;
/// Behind the player.
const FOLLOW_SPEED: f32 = 4.6;
/// Turn of the legs on a bench.
const SITTING: f32 = 1.3;
/// They stop and look at the player this close.
const NOTICE: f32 = 3.5;
/// Going further away ends a talk.
const EARSHOT: f32 = 6.0;
/// Drawn with fewer triangles from here on.
const COARSE: f32 = 14.0;
/// Not drawn further away.
const SIGHT: f32 = 60.0;

#[derive(Resource)]
pub struct Residents(pub Vec<Resident>);

/// A point on the way to a seat, with a rest there and something to say.
pub struct Stop {
    pub at: Vec3,
    pub rest: f32,
    pub say: Option<&'static str>,
}

/// A resident in the world.
#[derive(Component)]
pub struct Neighbour {
    pub who: Who,
    pub place: Option<Place>,
    /// Where this one stands or goes to.
    cell: [i32; 3],
    rest: f32,
    turns: i32,
    /// Of the steps, and how much the legs swing.
    pub phase: f32,
    pub walk: f32,
    pub joints: Vec<Entity>,
    /// Does not move at all (`iron.rs`).
    pub still: bool,
    /// Sits here at the fire (`guests.rs`), turned like this.
    pub seat: Option<(Vec3, f32)>,
    /// First walks there on this way (`arrivals.rs`).
    pub trail: VecDeque<Stop>,
    /// Sits on something that moves.
    pub ride: Option<(Vec3, f32)>,
    /// Stands here or hurries there (`lumm.rs`).
    pub post: Option<Vec3>,
    /// Just said on the way.
    pub said: Option<&'static str>,
    /// Is on the seat.
    settled: bool,
}

impl Neighbour {
    pub fn new(who: Who, cell: [i32; 3], place: Option<Place>, seat: Option<(Vec3, f32)>) -> Self {
        Self {
            who,
            place,
            cell,
            rest: if seat.is_some() { 0.0 } else { 1.0 },
            turns: 0,
            phase: 0.0,
            walk: 0.0,
            joints: vec![],
            still: false,
            seat,
            trail: VecDeque::new(),
            ride: None,
            post: None,
            said: None,
            settled: false,
        }
    }

    pub fn sits(&self) -> bool {
        self.settled || self.ride.is_some()
    }

    fn goal(&self) -> Vec3 {
        if let Some((at, _)) = self.ride {
            return at;
        }
        if let Some(at) = self.post {
            return at;
        }
        if let Some(stop) = self.trail.front() {
            return stop.at;
        }
        if let Some((at, _)) = self.seat {
            return at;
        }
        let floor = self.place.as_ref().and_then(|p| p.floor.get(&self.cell));
        feet(self.cell, floor.map_or(self.cell[1] as f32, |f| f.0)).into()
    }

    /// How far along a ray this one is.
    pub fn hit_by(&self, at: Vec3, origin: Vec3, dir: Vec3) -> Option<f32> {
        let half = Vec3::new(0.35, 0.0, 0.35);
        let high = at
            + half
            + Vec3::Y * if self.who == Who::Nimm || Who::SIBLINGS.contains(&self.who) { 1.45 } else { 1.9 };
        Some(Aabb::new((at - half).into(), high.into()).hit(origin.into(), dir.into())?.0)
    }
}

/// The talk with a resident.
#[derive(Resource, Default)]
pub struct Chat {
    pub with: Option<Who>,
    pub line: String,
    turn: usize,
    /// Just addressed: decide what to say.
    fresh: bool,
    recapture: bool,
}

impl Chat {
    pub fn greet(&mut self, who: Who, cursor: &mut CursorOptions) {
        if self.with.is_none() {
            self.recapture = release(cursor);
        }
        (self.with, self.fresh) = (Some(who), true);
    }

    fn end(&mut self, cursor: &mut CursorOptions) {
        if self.recapture {
            capture(cursor);
        }
        self.with = None;
    }
}

/// Every body fine and coarse.
#[derive(Resource)]
pub struct Bodies(HashMap<Who, [Rig; 2]>, Handle<SkinMaterial>);

impl Bodies {
    pub fn hip(&self, who: Who) -> f32 {
        self.0[&who][0].hip()
    }

    pub fn spawn(&self, commands: &mut Commands, n: Neighbour) {
        let turn = Quat::from_rotation_y(n.ride.or(n.seat).map_or(0.0, |s| s.1));
        let place = Transform::from_translation(n.goal()).with_rotation(turn);
        let root = commands.spawn((place, Visibility::default())).id();
        let joints = self.0[&n.who][0].dress(commands, root, &self.1);
        commands.entity(root).insert(Neighbour { joints, ..n });
    }
}

#[derive(Component)]
struct Panel;
#[derive(Component, Clone, Copy)]
enum Button {
    More,
    Trade(usize),
    Bye,
}

pub struct ResidentsPlugin;

impl Plugin for ResidentsPlugin {
    fn build(&self, app: &mut App) {
        let residents = app.world().resource::<Loaded>().0.residents.clone();
        app.insert_resource(Residents(residents))
            .init_resource::<Chat>()
            .add_systems(Startup, setup)
            .add_systems(Update, (settle, stroll, talk).chain().after(crate::player::move_player));
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut bindposes: ResMut<Assets<SkinnedMeshInverseBindposes>>,
    mut skins: ResMut<Assets<SkinMaterial>>,
) {
    macro_rules! files {
        ($name:literal) => {
            [
                &include_bytes!(concat!("../creatures/", $name, ".bin"))[..],
                &include_bytes!(concat!("../creatures/", $name, "_far.bin"))[..],
            ]
        };
    }
    let files = [
        (Who::Marla, files!("marla")),
        (Who::Bolko, files!("bolko")),
        (Who::Nimm, files!("nimm")),
        (Who::Lumm, files!("lumm")),
        (Who::Fenn, files!("fenn")),
        (Who::Ilk, files!("ilk")),
        (Who::Mirror, files!("marla_dark")),
        (Who::Iron, files!("bolko_dark")),
        (Who::Korbin, files!("korbin")),
        (Who::Hunter, files!("korbin_dark")),
        (Who::Smuggler, files!("knut")),
        (Who::Pirate, files!("knut_dark")),
    ];
    let rigs = files.map(|(who, f)| (who, f.map(|f| Rig::new(f, &mut meshes, &mut bindposes))));
    commands.insert_resource(Bodies(rigs.into(), skins.add(SkinMaterial::default())));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            bottom: Val::Px(92.0),
            width: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        GlobalZIndex(4),
        Visibility::Hidden,
        Panel,
    ));
}

/// Moving in and out, and the morning presents.
pub fn settle(
    mut commands: Commands,
    clock: Res<SimClock>,
    day: Res<DayTime>,
    blocks: Res<Blocks>,
    bodies: Res<Bodies>,
    mut residents: ResMut<Residents>,
    mut console: ResMut<Console>,
    mut voice: ResMut<Voice>,
    mut tale: ResMut<Tale>,
    evening: Res<Evening>,
    mut present: Query<(Entity, &mut Neighbour)>,
    mut wait: Local<f32>,
    mut was_light: Local<Option<bool>>,
    mut warned: Local<Option<(i32, [i32; 3])>>,
    // World, and which state every bed has seen: changes, who is known, whether Nimm would move below, daylight, party.
    mut seen: Local<(i32, HashMap<[i32; 3], (u64, u32, bool, bool, bool)>)>,
) {
    let world = &blocks.0;
    let number = world.generator.world;
    let light = (6.0..18.0).contains(&day.hours);
    if was_light.replace(light) == Some(false) && light {
        for r in residents.0.iter_mut().filter(|r| r.happy) {
            r.gift = r.who.person().gift.is_some();
        }
    }
    *wait -= clock.dt;
    if seen.0 == number && (*wait > 0.0 || clock.dt <= 0.0) {
        return;
    }
    *wait = LOOK_SECONDS;
    if seen.0 != number {
        *seen = (number, HashMap::new());
    }
    let beds = if number == SHOWCASE { vec![] } else { world.beds() };
    seen.1.retain(|bed, _| beds.contains(bed));
    for r in residents.0.iter_mut().filter(|r| r.world == number && !r.away) {
        let [x, y, z] = r.bed;
        if world.block(x, y, z).is_some_and(|b| b != Block::BedHead) {
            r.away = true;
            console.say(format!("{} hat kein Bett mehr und zieht aus", r.who.person().name));
        }
    }
    let moved = residents.0.iter().filter(|r| !r.away).fold(0, |all, r| all | r.who.bit());
    if tale.story.moved != moved {
        tale.story.moved = moved;
    }
    let below = residents.0.iter().any(|r| r.who == Who::Nimm && !r.away && r.world < 0);
    if (tale.story.grove, tale.story.below) != (world.grove, below) {
        (tale.story.grove, tale.story.below) = (world.grove, below);
    }
    if tale.story.has_mirror() && tale.story.met & Who::Mirror.bit() == 0 {
        tale.story.met |= Who::Mirror.bit();
    }
    // Moved out, too far away, in another world, or at the party.
    let lives = |r: &&Resident| {
        r.world == number && !r.away && beds.contains(&r.bed) && !evening.sitting.contains(&r.who)
    };
    for (e, n) in present.iter().filter(|(_, n)| n.seat.is_none() && n.post.is_none()) {
        if !residents.0.iter().filter(lives).any(|r| r.who == n.who) {
            commands.entity(e).despawn();
        }
    }
    let wants = tale.story.knows_sky();
    let state = (world.changes, tale.story.met, wants, light, evening.party);
    let Some(&bed) = beds.iter().find(|b| seen.1.get(*b) != Some(&state)) else { return };
    seen.1.insert(bed, state);
    let place = world.place(bed);
    if !tale.story.housed && place.as_ref().is_some_and(|p| p.home.is_livable()) {
        tale.story.housed = true;
    }
    let goes = |p: &Place| light && wants && returns(number, bed, p, &residents.0);
    if place.as_ref().is_some_and(goes)
        && let Some(nimm) = residents.0.iter_mut().find(|r| r.who == Who::Nimm)
    {
        console.say(format!("Nimm zieht um: „{STAYS}“"));
        voice.say_words(STAYS);
        (nimm.world, nimm.bed) = (number, bed);
    }
    // Nobody lives in the gloom.
    let gloomy = place.as_ref().is_some_and(|p| p.home.is_livable() && !p.peaceful);
    if gloomy && warned.replace((number, bed)) != Some((number, bed)) {
        console.say("Ein gutes Haus. Aber solange es hier so düster ist, zieht niemand ein".into());
    }
    // Nobody moves at night.
    let arrived =
        place.as_ref().filter(|_| light).and_then(|p| newcomer(number, bed, p, &residents.0, tale.story.met));
    if let Some(who) = arrived {
        console.say(format!("{} zieht ein: „{}“", who.person().name, who.person().hello));
        voice.say_words(who.person().hello);
        match residents.0.iter_mut().find(|r| r.who == who) {
            Some(back) => (back.world, back.bed, back.away) = (number, bed, false),
            None => residents.0.push(Resident::new(who, number, bed)),
        }
    }
    let Some(who) = residents.0.iter().filter(lives).find(|r| r.bed == bed).map(|r| r.who) else { return };
    if let Some((_, mut n)) =
        present.iter_mut().find(|(_, n)| n.who == who && n.seat.is_none() && n.post.is_none())
    {
        n.place = place;
        return;
    }
    let entry = place.as_ref().and_then(|p| p.entry);
    bodies.spawn(&mut commands, Neighbour::new(who, entry.unwrap_or(bed), place, None));
}

pub fn stroll(
    clock: Res<SimClock>,
    player: Res<Player>,
    chat: Res<Chat>,
    bodies: Res<Bodies>,
    mut present: Query<(&mut Neighbour, &mut Transform, &mut Visibility, &mut Mesh3d)>,
    mut joints: Query<&mut Transform, Without<Neighbour>>,
) {
    let (dt, me) = (clock.dt, Vec3::from(player.body.pos));
    for (mut n, mut tf, mut visible, mut mesh) in &mut present {
        let to_me = me - tf.translation;
        let near = to_me.length() < SIGHT;
        visible.set_if_neq(if near { Visibility::Inherited } else { Visibility::Hidden });
        let far = to_me.length() > COARSE;
        mesh.set_if_neq(Mesh3d(bodies.0[&n.who][far as usize].mesh.clone()));
        if n.still {
            continue;
        }
        // Something was built here: step aside.
        if let Some(floor) = n.place.as_ref().map(|p| &p.floor)
            && !floor.contains_key(&n.cell)
            && let Some(&other) = floor.keys().next()
        {
            n.cell = other;
            tf.translation = n.goal();
        }
        if n.ride.is_some() {
            tf.translation = n.goal();
        }
        if n.rest <= 0.0 && n.ride.is_none() && n.goal().distance(tf.translation) < 0.02 {
            if let Some(stop) = n.trail.pop_front() {
                (n.rest, n.said) = (stop.rest, stop.say);
            } else if n.seat.is_some() {
                n.settled = true;
            }
        }
        let on_the_way = !n.trail.is_empty() || n.seat.is_some() && !n.sits();
        // Stands still for a moment on the way.
        let way = if on_the_way && n.rest > 0.0 { Vec3::ZERO } else { n.goal() - tf.translation };
        // Nobody stops in the wall between two cells.
        let arrived = way.length() < 0.02;
        // Who is lost watches the player from across a hall.
        let lost = n.post.is_some() && n.who != Who::Iron;
        let notice = if lost { 5.0 * NOTICE } else { NOTICE };
        let greets = arrived && !on_the_way && (chat.with == Some(n.who) || to_me.length() < notice);
        let pace = match n.post {
            Some(_) => FOLLOW_SPEED,
            None if on_the_way => HIKE_SPEED,
            None => STROLL_SPEED,
        };
        if !arrived {
            tf.translation += way.clamp_length_max(pace * dt);
        } else if !greets {
            n.rest -= dt;
        }
        if n.rest <= 0.0 && arrived && n.seat.is_none() {
            n.turns += 1;
            let r = hash2(n.who as u64 + 5, n.turns, clock.steps as i32);
            let ways = n.place.as_ref().and_then(|p| p.floor.get(&n.cell)).map_or(&[][..], |f| &f.1);
            if let Some(&next) = ways.get((r * ways.len() as f32) as usize) {
                n.cell = next;
            }
            // Often several steps in a row.
            n.rest = if r > 0.6 { 1.0 + r * 4.0 } else { 0.0 };
        }
        let look = if greets { Some(to_me) } else { (!arrived).then_some(way) };
        let yaw = tf.rotation.to_euler(EulerRot::YXZ).0;
        let turn = look.map_or(yaw, |d| (-d.x).atan2(-d.z));
        // Whoever sits only turns the head.
        let body = n.ride.or(n.seat).filter(|_| n.sits()).map_or(turn, |s| s.1);
        tf.rotation = tf.rotation.slerp(Quat::from_rotation_y(body), (dt * 5.0).min(1.0));
        let sits = match () {
            // The legs lie flat on the plank.
            _ if n.ride.is_some() => 1.62,
            _ if n.sits() => SITTING,
            _ => 0.0,
        };

        // Legs and arms swing while walking; the head is faster than the body.
        n.walk += ((!arrived) as u8 as f32 - n.walk) * (dt * 8.0).min(1.0);
        n.phase += dt * n.walk * 6.0;
        let (t, swing) = (clock.seconds + n.who as i32 as f32 * 1.7, n.phase.sin() * n.walk);
        let (breath, rx) = ((t * 1.8).sin(), Quat::from_rotation_x);
        let ahead = (tf.rotation.inverse() * Quat::from_rotation_y(turn)).to_euler(EulerRot::YXZ).0;
        let head = ahead.clamp(-0.8, 0.8) + (t * 0.4).sin() * 0.12 * !greets as u8 as f32;
        // Both crutches go ahead together, then the one leg.
        let crutches = n.who == Who::Mirror;
        let arm = |s: f32| {
            let ahead = if crutches { 0.7 } else { s };
            rx(ahead * swing * 0.4 + 0.02 * breath) * Quat::from_rotation_z(s * 0.02 * breath)
        };
        let turns = [
            Quat::from_rotation_z(swing * 0.02),
            Quat::from_euler(EulerRot::YXZ, swing * 0.06, breath * 0.012, 0.0),
            Quat::from_euler(EulerRot::YXZ, head, (t * 0.9).sin() * 0.03, 0.0),
            arm(1.0),
            arm(-1.0),
            rx(sits - swing * if crutches { 0.06 } else { 0.45 }),
            rx(sits + swing * if crutches { -0.4 } else { 0.45 }),
        ];
        for (&joint, turn) in n.joints.iter().zip(turns) {
            if let Ok(mut joint) = joints.get_mut(joint) {
                joint.rotation = turn;
            }
        }
    }
}

/// What the panel shows; it is rebuilt when this changes.
#[derive(PartialEq, Clone)]
struct View {
    who: Who,
    line: String,
    trades: Vec<bool>,
}

/// Something was found that this Marla has not seen.
fn has_news(who: Who, s: &bricks_world::Story) -> bool {
    match who {
        Who::Marla => SHIP.is_new(&s.wreck),
        Who::Mirror => DEEP.is_new(&s.deep),
        _ => false,
    }
}

/// What Marla or her mirror image says about the ship and the board.
fn marla(who: Who, place: Option<&Place>, tale: &mut Tale, console: &mut Console) -> Option<&'static str> {
    let (area, hangs) = place.map_or((0.0, false), |p| (p.home.area, p.board));
    let (story, board) = (&mut tale.story, hangs && area >= BOARD_SPACE);
    let had = *story;
    let words = match who {
        Who::Marla => SHIP.tell(&mut story.wreck, board),
        Who::Mirror => DEEP.tell(&mut story.deep, board),
        _ => return None,
    };
    if hangs && !board && words.is_some() {
        console.say(format!("Das Zuhause ist zu klein für die Wandtafel: {area:.0} von {BOARD_SPACE} m²"));
    } else if !had.wreck.has_compass() && story.wreck.has_compass() {
        console.say("Der Kompass oben rechts zeigt jetzt immer zum Start".into());
    } else if had.deep.hung == 1 && story.deep.hung == 2 {
        console.say("Der Anker oben rechts (Taste H) bringt dich von unten einmal am Tag nach Hause".into());
    }
    words
}

fn talk(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    buttons: Query<&Button>,
    player: Res<Player>,
    present: Query<(&Neighbour, &Transform)>,
    root: Single<(Entity, &mut Visibility), With<Panel>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut residents: ResMut<Residents>,
    mut bag: ResMut<Bag>,
    mut tale: ResMut<Tale>,
    mut console: ResMut<Console>,
    // More than 16 are not allowed.
    (mut chat, mut voice, mut sounds): (ResMut<Chat>, ResMut<Voice>, ResMut<Sounds>),
    evening: Res<Evening>,
    blocks: Res<Blocks>,
    mut shown: Local<Option<View>>,
) {
    let (root, mut visible) = root.into_inner();
    let pressed = click.0.and_then(|e| buttons.get(e).ok().copied());
    let partner = present.iter().find(|(n, _)| Some(n.who) == chat.with);
    let lives =
        |n: &Neighbour| n.seat.is_some() || n.post.is_some() || residents.0.iter().any(|r| r.who == n.who);
    let Some((n, tf)) = partner.filter(|(n, _)| lives(n)) else {
        if chat.with.is_some() {
            chat.end(&mut cursor);
            voice.hush();
        }
        if shown.take().is_some() {
            *visible = Visibility::Hidden;
            commands.entity(root).despawn_children();
        }
        return;
    };
    let away = tf.translation.distance(player.body.pos.into()) > EARSHOT;
    // A click beside the panel catches the mouse again.
    let caught = !chat.fresh && cursor.grab_mode != CursorGrabMode::None;
    if away
        || caught
        || bag.open
        || keys.just_pressed(KeyCode::Escape)
        || matches!(pressed, Some(Button::Bye))
    {
        chat.end(&mut cursor);
        voice.hush();
        return;
    }

    let person = n.who.person();
    let things = |(item, n): (Item, u32)| format!("{n}x {}", item.name());
    let fresh = std::mem::take(&mut chat.fresh);
    let resident = residents.0.iter_mut().find(|r| r.who == n.who && n.seat.is_none() && n.post.is_none());
    if let Some(r) = resident {
        if fresh {
            let met = Deed::Met(r.who);
            // Only a look ahead: the deed itself counts in `quests.rs`.
            let side = { tale.story }.side_deed(met).pop();
            chat.line = if let Some(side) = side {
                tale.deeds.push(met);
                side.said.into()
            } else if n.place.as_ref().is_none_or(|p| !p.home.is_livable()) {
                let lacks = n.place.iter().flat_map(|p| &p.home.lacks).map(|l| l.name()).collect::<Vec<_>>();
                format!("So kann ich hier nicht wohnen. Es fehlt: {}.", lacks.join(", "))
            } else if r.who == Who::Nimm && r.happy && tale.story.wants_sky() {
                let side = { tale.story }.side_deed(Deed::Sky).pop();
                tale.deeds.push(Deed::Sky);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.who == Who::Nimm && tale.story.wants_seals() {
                let side = { tale.story }.side_deed(Deed::Seals).pop();
                tale.deeds.push(Deed::Seals);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.who == Who::Bolko && tale.story.wants_oven() {
                let side = { tale.story }.side_deed(Deed::Oven).pop();
                tale.deeds.push(Deed::Oven);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.who == Who::Bolko && tale.story.wants_glass() {
                if bag.items.count(SILVER.0) < SILVER.1 {
                    GLASS_ASKED.into()
                } else {
                    bag.items.remove(SILVER.0, SILVER.1);
                    let made = Deed::Glass;
                    let side = { tale.story }.side_deed(made).pop();
                    tale.deeds.push(made);
                    side.map_or(String::new(), |s| s.said.into())
                }
            } else if r.happy
                && let Some(words) = marla(r.who, n.place.as_ref(), &mut tale, &mut console)
            {
                words.into()
            } else if r.who == Who::Lumm && r.happy && tale.story.wants_hearts() {
                if bag.items.count(HEARTS.0) < HEARTS.1 {
                    HEARTS_ASKED.into()
                } else {
                    bag.items.remove(HEARTS.0, HEARTS.1);
                    let side = { tale.story }.side_deed(Deed::Lamp).pop();
                    tale.deeds.push(Deed::Lamp);
                    side.map_or(String::new(), |s| s.said.into())
                }
            } else if r.who == Who::Fenn && r.happy && tale.story.wants_star() {
                let side = { tale.story }.side_deed(Deed::Star).pop();
                tale.deeds.push(Deed::Star);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.who == Who::Fenn && r.happy && tale.story.wants_ore() {
                if bag.items.count(ORE.0) < ORE.1 {
                    ORE_ASKED.into()
                } else {
                    bag.items.remove(ORE.0, ORE.1);
                    let side = { tale.story }.side_deed(Deed::Sign).pop();
                    tale.deeds.push(Deed::Sign);
                    side.map_or(String::new(), |s| s.said.into())
                }
            } else if r.who == Who::Iron && r.happy && !tale.story.has_ironwork() {
                let side = { tale.story }.side_deed(Deed::Ironwork).pop();
                tale.deeds.push(Deed::Ironwork);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.who == Who::Iron && r.happy && tale.story.wants_grill() {
                let side = { tale.story }.side_deed(Deed::Grill).pop();
                tale.deeds.push(Deed::Grill);
                side.map_or(String::new(), |s| s.said.into())
            } else if r.fulfil(n.place.as_ref(), &mut bag.items) {
                console.say(format!("Bekommen: {}", things(person.reward)));
                person.thanks.into()
            } else if let Some(gift) = person.gift.filter(|_| r.gift)
                && bag.items.add(gift.0, gift.1) == 0
            {
                r.gift = false;
                console.say(format!("Geschenk: {}", things(gift)));
                GIFT.into()
            } else if r.happy {
                chat.turn += 1;
                let lines = person.talk[1];
                lines[chat.turn % lines.len()].into()
            } else if bag.items.slots.iter().all(|s| s.is_some()) {
                // Or the wish seems to go unnoticed.
                format!("{} (Deine Tasche ist voll, eine Belohnung passt nicht hinein.)", person.asks)
            } else {
                person.asks.into()
            };
        }
        match pressed {
            Some(Button::More) if r.happy && has_news(r.who, &tale.story) => {
                if let Some(words) = marla(r.who, n.place.as_ref(), &mut tale, &mut console) {
                    chat.line = words.into();
                }
            }
            Some(Button::More) => {
                chat.turn += 1;
                let lines = person.talk[r.happy as usize];
                // The wish comes up again and again.
                let turn = chat.turn % (lines.len() + !r.happy as usize);
                chat.line = lines.get(turn).unwrap_or(&person.asks).to_string();
            }
            Some(Button::Trade(i)) => {
                chat.line = match person.trades.get(i) {
                    Some(deal) if trade(&mut bag.items, deal) => format!("{}, bitte sehr.", things(deal.1)),
                    Some(deal) if bag.items.count(deal.0.0) < deal.0.1 => {
                        format!("Dafür brauche ich {}.", things(deal.0))
                    }
                    _ => "Deine Tasche ist voll.".into(),
                };
            }
            _ => {}
        }
    } else if n.who == Who::Iron {
        // Where he stood still.
        let [first, needs] = person.seeks;
        if fresh && tale.story.is_wound() || matches!(pressed, Some(Button::More)) && chat.line == first {
            chat.line = needs.into();
        } else if fresh && !tale.story.key {
            chat.line = STILL.into();
        } else if fresh || chat.line == needs && matches!(pressed, Some(Button::More)) {
            if !tale.story.is_wound() {
                tale.story.met |= Who::Iron.bit();
                sounds.play(Sound::Tick);
            }
            chat.line = first.into();
        }
    } else if matches!(n.who, Who::Smuggler | Who::Pirate) {
        if fresh || matches!(pressed, Some(Button::More)) {
            chat.turn += 1;
            let (words, made) = knut::talk(n.who, &mut tale.story, &mut bag.items, chat.turn);
            chat.line = words.into();
            if let Some(lining) = made {
                sounds.play(Sound::LevelUp);
                console.say(format!("Deine Bootstruhe trägt jetzt auch {}", lining.takes));
            }
        }
    } else if matches!(n.who, Who::Korbin | Who::Hunter) && n.post.is_some() {
        if fresh || matches!(pressed, Some(Button::More)) {
            chat.turn += 1;
            let talk = if n.who == Who::Korbin { korbin::talk } else { hunt::talk };
            let (words, deed) = talk(&tale.story, &mut bag.items, chat.turn);
            chat.line = words.into();
            tale.story.met |= n.who.bit();
            if deed == Some(Deed::Knife) {
                bag.items.add(Item::Maggot, MAGGOTS);
                console.say(format!("Bekommen: {}", things((Item::Maggot, MAGGOTS))));
            }
            if deed == Some(Deed::Bread) {
                // They celebrate this evening, if everybody has a home.
                tale.story.party = 0;
            }
            tale.deeds.extend(deed);
        }
    } else if n.post.is_some() && !tale.story.is_free(n.who) {
        // In the mine or the cave.
        if fresh && n.who == Who::Fenn {
            let bright = blocks.0.remembers(tale.story.painted);
            chat.line = HIDING[1 + bright as usize].into();
            tale.story.led = bright;
        } else if fresh && n.who == Who::Ilk {
            let sung = tale.story.is_sung();
            chat.line = SINGING[1 + sung as usize].into();
            tale.story.led = sung;
        } else if fresh {
            chat.line = RESCUE[1 + tale.story.led as usize].into();
            tale.story.led = true;
        }
    } else if fresh || matches!(pressed, Some(Button::More)) {
        let bit = n.who.bit();
        let known = tale.story.met & bit != 0;
        let lines = match () {
            _ if evening.party && !Who::SIBLINGS.contains(&n.who) => vec![person.party],
            _ if known => vec![person.again, person.seeks[1]],
            _ => person.seeks.to_vec(),
        };
        chat.turn = if fresh { 0 } else { chat.turn + 1 };
        chat.line = lines[chat.turn % lines.len()].into();
        if n.who == Who::Korbin && !tale.story.has(Deed::Feast) {
            tale.deeds.push(Deed::Feast);
        }
        if chat.line == person.seeks[1] {
            tale.story.met |= bit;
        }
    }
    if fresh || pressed.is_some() {
        voice.say_words(&chat.line);
    }
    // The reward for a wish may just have come.
    let happy = residents.0.iter().any(|r| r.who == n.who && r.happy && n.seat.is_none());
    let trades = if happy { person.trades } else { &[] };
    let view = View {
        who: n.who,
        line: chat.line.clone(),
        trades: trades.iter().map(|((item, n), _)| bag.items.count(*item) >= *n).collect(),
    };
    if shown.as_ref() == Some(&view) {
        return;
    }
    *visible = Visibility::Inherited;
    let sheet = Node {
        width: Val::Vw(64.0),
        max_width: Val::Px(640.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
        ..default()
    };
    commands.entity(root).despawn_children().with_children(|root| {
        root.spawn((panel(sheet), Clickable)).with_children(|p| {
            let name = if view.line == STILL { "Der Mann, der stillsteht" } else { person.name };
            p.spawn(label(name, 15.0, GOLD));
            p.spawn(label(&view.line, 16.0, TEXT));
            p.spawn(Node {
                flex_wrap: FlexWrap::Wrap,
                column_gap: Val::Px(8.0),
                row_gap: Val::Px(8.0),
                ..default()
            })
            .with_children(|row| {
                let mut button = |text: &str, name: String, action: Button, bright: bool| {
                    row.spawn((pill(bright), Name::new(name), action)).with_children(|b| {
                        b.spawn(label(text, 14.0, if bright { INK } else { TEXT }));
                    });
                };
                button("Erzähl mal", "more".into(), Button::More, false);
                for (i, (&(give, get), &possible)) in trades.iter().zip(&view.trades).enumerate() {
                    let text = format!("{} für {}", things(get), things(give));
                    button(&text, format!("trade{i}"), Button::Trade(i), possible);
                }
                button("Tschüss", "bye".into(), Button::Bye, false);
            });
        });
    });
    *shown = Some(view);
}
