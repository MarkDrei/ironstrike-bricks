//! Breaking and placing blocks: aim (crosshair or touch point), hold until the block's break time
//! has passed, then it pops away into the bag; right click or a short tap uses the held item. Also
//! draws the crosshair and the highlight on the aimed block.

use bevy::ecs::system::SystemParam;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::items::Tool;
use bricks_world::noise::hash2;
use bricks_world::parts::{Look, cell_distance};
use bricks_world::physics::raycast;
use bricks_world::residents::feet;
use bricks_world::ruins::{HANDS, Picture, SEALS, Site};
use bricks_world::sound::{Sound, Stuff};
use bricks_world::stamina::{self, Stamina};
use bricks_world::story::{Deed, INSCRIPTIONS, MEMORIES, ORE};
use bricks_world::{Block, Generator, Item, Skill, World};

use crate::beasts::{Beast, BeastParts, Falling, Land, Motion};
use crate::boat::Ship;
use crate::building::Building;
use crate::config::Settings;
use crate::console::Console;
use crate::critters::{Critter, CritterParts, Hurt, Killed};
use crate::ferryman::Ferryman;
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::leaves::Loose;
use crate::needs::Condition;
use crate::player::{Controls, MainCamera, Player};
use crate::quests::Tale;
use crate::residents::{Chat, Neighbour};
use crate::sky::DayTime;
use crate::sound::Sounds;
use crate::touch::TouchState;
use crate::world::{Blocks, Terrain};

/// How far the player reaches, in metres (= blocks).
pub const REACH: f32 = 5.0;
const POP_SECONDS: f32 = 0.35;
/// Creatures are hit from this far away, this often.
const BLOW_REACH: f32 = 3.2;
pub const BLOW_SECONDS: f32 = 0.45;
/// From the begin of a swing until it lands.
pub const BLOW_LANDS: f32 = 0.13;
/// With a sword the third blow in a row is a heavy one from above: seconds, when it lands, its strength and its cost.
pub const HEAVY_SECONDS: f32 = 0.75;
pub const HEAVY_LANDS: f32 = 0.24;
const HEAVY_FORCE: f32 = 1.7;
const HEAVY_COST: f32 = 1.5;
/// A row goes on when the next blow begins this soon after the last one.
const ROW_SECONDS: f32 = 1.1;
const MARK_SECONDS: f32 = 0.22;

#[derive(Resource)]
pub struct Mining {
    /// Blocks break this many times faster (console).
    pub factor: f32,
    target: Option<[i32; 3]>,
    seconds: f32,
    /// Blocks broken so far (reported to the tests).
    pub broken: u32,
    pub placed: u32,
    /// Working on a block right now.
    pub working: bool,
    /// Seconds since the last blow at a creature or into the air began.
    pub swing: f32,
    /// Which blow of a row it is: from the right, from the left, from above.
    pub row: usize,
    /// The blow that is about to land: at whom, seen from where to where.
    blow: Option<(Option<Entity>, Vec3)>,
    /// A creature can be hit right now.
    in_reach: bool,
    /// The last blow that landed: seconds left to show it, where on the screen, and how it went.
    mark: (f32, Option<Vec2>, Mark),
    /// Seconds until the next blow, or the next stroke of digging.
    rest: f32,
    /// Trembling hands: this stroke of digging slips off and does nothing.
    pub slips: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    Hit,
    Last,
    Miss,
}

/// What using the thing in the hand involves.
#[derive(SystemParam)]
struct Hands<'w, 's> {
    controls: Res<'w, Controls>,
    player: Res<'w, Player>,
    hotbar: Res<'w, Hotbar>,
    bag: ResMut<'w, Bag>,
    building: Res<'w, Building>,
    ship: ResMut<'w, Ship>,
    console: ResMut<'w, Console>,
    sounds: ResMut<'w, Sounds>,
    tale: ResMut<'w, Tale>,
    condition: ResMut<'w, Condition>,
    ferryman: ResMut<'w, Ferryman>,
    day: ResMut<'w, DayTime>,
    beasts: Query<'w, 's, (Entity, &'static mut Beast, &'static mut Motion)>,
    parts: Res<'w, BeastParts>,
    land: ResMut<'w, Land>,
    neighbours: Query<'w, 's, (&'static Neighbour, &'static Transform), Without<Highlight>>,
    critters: Query<'w, 's, (Entity, &'static mut Critter)>,
    critter_parts: Res<'w, CritterParts>,
    chat: ResMut<'w, Chat>,
    cursor: Single<'w, 's, &'static mut CursorOptions, With<PrimaryWindow>>,
    loose: ResMut<'w, Loose>,
    choir: ResMut<'w, crate::ilk::Choir>,
    parry: Res<'w, crate::guard::Parry>,
}

impl Default for Mining {
    fn default() -> Self {
        Self {
            factor: 1.0,
            target: None,
            seconds: 0.0,
            broken: 0,
            placed: 0,
            working: false,
            swing: 9.0,
            row: 0,
            blow: None,
            in_reach: false,
            mark: (0.0, None, Mark::Hit),
            rest: 0.0,
            slips: false,
        }
    }
}

#[derive(Component)]
struct Highlight;

#[derive(Component)]
struct Crosshair;

/// Shows for a moment that a blow has hit.
#[derive(Component)]
struct HitMark;

/// A broken block hopping up and shrinking away.
#[derive(Component)]
struct Pop(f32);

pub struct MiningPlugin;

impl Plugin for MiningPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Mining>()
            .add_systems(Startup, spawn)
            .add_systems(Update, (mine.after(crate::building::hammer), marks, pop).chain());
    }
}

fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::from_length(1.01))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(0.0, 0.0, 0.0, 0.15),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        Transform::default(),
        Visibility::Hidden,
        NotShadowCaster,
        Highlight,
    ));
    commands.spawn((
        Text::new("+"),
        TextFont::from_font_size(28.0),
        TextColor(Color::srgba(1.0, 1.0, 1.0, 0.8)),
        Node {
            position_type: PositionType::Absolute,
            left: Val::Percent(50.0),
            top: Val::Percent(50.0),
            margin: UiRect { left: Val::Px(-8.0), top: Val::Px(-18.0), ..default() },
            ..default()
        },
        Visibility::Hidden,
        Crosshair,
    ));
    commands.spawn((
        Text::new("×"),
        TextFont::from_font_size(46.0),
        TextColor(Color::WHITE),
        Node { position_type: PositionType::Absolute, ..default() },
        Visibility::Hidden,
        HitMark,
    ));
}

fn uses_crosshair(touch: &TouchState, settings: &Settings) -> bool {
    !touch.seen && !settings.orbit_view && settings.cam.is_none()
}

/// Where the player points: origin and direction.
pub fn aim(
    controls: &Controls,
    touch: &TouchState,
    settings: &Settings,
    window: &Window,
    (cam, at): (&Camera, &GlobalTransform),
) -> Option<(Vec3, Vec3)> {
    let Some(p) = controls.hold_at.or(controls.tap_at) else {
        return uses_crosshair(touch, settings).then(|| (at.translation(), *at.forward()));
    };
    // The camera's picture may be smaller than the window (graphics option).
    let p = p / window.size() * cam.logical_viewport_size().unwrap_or(window.size());
    cam.viewport_to_world(at, p).ok().map(|r| (r.origin, *r.direction))
}

fn mine(
    mut commands: Commands,
    mut hands: Hands,
    settings: Res<Settings>,
    touch: Res<TouchState>,
    window: Single<&Window, With<PrimaryWindow>>,
    clock: Res<crate::testhook::SimClock>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut state: ResMut<Mining>,
    camera: Single<(&Camera, &GlobalTransform), With<MainCamera>>,
    mut highlight: Single<
        (&mut Transform, &mut Visibility, &MeshMaterial3d<StandardMaterial>),
        With<Highlight>,
    >,
    mut crosshair: Single<&mut Visibility, (With<Crosshair>, Without<Highlight>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
) {
    **crosshair = if uses_crosshair(&touch, &settings) { Visibility::Inherited } else { Visibility::Hidden };

    let miss = hash2(0x5117, clock.steps as i32, 3) < hands.condition.needs.misses();
    // PC aims through the screen centre all the time; touch only while a finger holds still.
    let ray = aim(&hands.controls, &touch, &settings, &window, *camera);
    let used = hands.controls.place || hands.controls.tap_at.is_some();
    if used && ray.is_some_and(|(o, d)| hands.ferryman.is_aimed(o, d)) {
        hands.ferryman.asked = true;
        return;
    }
    if hands.hotbar.held(&hands.bag) == Some(Item::Hammer) {
        state.working = hands.building.struck;
        (state.in_reach, state.blow, state.swing) = (false, None, BLOW_SECONDS);
        *highlight.1 = Visibility::Hidden;
        return;
    }
    let neighbour = ray.and_then(|(o, d)| {
        let near = hands.neighbours.iter();
        let near = near.filter_map(|(n, tf)| Some((n.hit_by(tf.translation, o, d)?, n.who)));
        let (far, who) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
        let (o, d) = (o.to_array(), d.to_array());
        let clear = raycast(o, d, far, |x, y, z| {
            // Whoever sits on a bench is not behind it.
            blocks.solid(x, y, z) && blocks.0.block(x, y, z) != Some(Block::Bench)
        })
        .is_none()
            && blocks.0.parts().hit(o, d, far).is_none();
        (far < REACH && clear).then_some(who)
    });
    if let Some(who) = neighbour {
        (state.working, state.seconds, state.in_reach, state.blow) = (false, 0.0, false, None);
        *highlight.1 = Visibility::Hidden;
        if used {
            hands.chat.greet(who, &mut hands.cursor);
        }
        return;
    }
    if used
        && let Some((o, d)) = ray
        && let Some((e, far)) = critter_at(&hands, &blocks, o.to_array(), d.to_array())
        // A tap at game that can be reached is a blow.
        && !(far < BLOW_REACH && hands.hunts(e))
    {
        feed(&mut commands, &mut hands, e);
        return;
    }
    state.rest = (state.rest - clock.dt).max(0.0);
    let crystal = ray.and_then(|(o, d)| {
        let (o, d) = (o.to_array(), d.to_array());
        let (i, far) = blocks.0.crystal_at(o, d)?;
        (far < REACH && raycast(o, d, far, |x, y, z| blocks.solid(x, y, z)).is_none()).then_some(i)
    });
    if let Some(i) = crystal {
        (state.working, state.seconds, state.in_reach, state.blow) = (false, 0.0, false, None);
        *highlight.1 = Visibility::Hidden;
        if used || hands.controls.mine && state.rest == 0.0 {
            // Holding the button down does not play on.
            state.rest = if hands.controls.mine { 0.6 } else { 0.0 };
            hands.choir.struck = Some(i);
        }
        return;
    }
    // A creature in reach comes before the blocks behind it.
    let foe = ray.and_then(|(o, d)| {
        let (start, dir) = (o.to_array(), d.to_array());
        let near = hands.beasts.iter().filter_map(|(e, b, _)| Some((b.0.hit_by(start, dir)?, e)));
        let game = hands.critters.iter().filter(|(e, _)| hands.hunts(*e));
        let game = game.filter_map(|(e, c)| Some((c.0.hit_by(start, dir)?, e)));
        let (far, e) = near.chain(game).min_by(|a, b| a.0.total_cmp(&b.0))?;
        let clear = raycast(start, dir, far, |x, y, z| blocks.solid(x, y, z)).is_none()
            && blocks.0.parts().hit(start, dir, far).is_none();
        (far < BLOW_REACH && clear).then_some((e, o + d * far))
    });
    state.in_reach = foe.is_some();
    state.swing += clock.dt;
    let heavy = state.row == 2;
    if state.swing >= if heavy { HEAVY_LANDS } else { BLOW_LANDS }
        && let Some((aimed, at)) = state.blow.take()
        && let Some((foe, at)) = foe.or(aimed.map(|e| (e, at)))
    {
        let landed = if miss {
            Some(Mark::Miss)
        } else {
            strike(&mut commands, &mut hands, foe, at, clock.seconds, heavy)
                .or_else(|| hunt(&mut commands, &mut hands, foe, heavy))
                .map(|last| if last { Mark::Last } else { Mark::Hit })
        };
        if let Some(mark) = landed {
            // A word takes longer to read.
            let seconds = if miss { 2.5 * MARK_SECONDS } else { MARK_SECONDS };
            state.mark = (seconds, state.mark.1, mark);
        }
    }
    let finger = hands.controls.hold_at.or(hands.controls.tap_at);
    let skill = hands.bag.skills.factor(Skill::Fighting);
    let sword = matches!(hands.hotbar.held(&hands.bag), Some(Item::Tool(Tool::Sword, _) | Item::StarHammer));
    let parries = hands.parry.guard.up;
    let blow = |state: &mut Mining, sounds: &mut Sounds, stamina: &mut Stamina| {
        if state.rest == 0.0 && !parries {
            state.row = if sword && state.swing < ROW_SECONDS { (state.row + 1) % 3 } else { 0 };
            let heavy = state.row == 2;
            state.rest = if heavy { HEAVY_SECONDS } else { BLOW_SECONDS };
            stamina.spend(stamina::BLOW * if heavy { HEAVY_COST } else { 1.0 }, skill);
            state.swing = 0.0;
            state.blow = Some((foe.map(|f| f.0), foe.map_or(Vec3::ZERO, |f| f.1)));
            state.mark.1 = finger;
            sounds.play_as(Sound::Swish, 0.8, 0.9 + 0.2 * (clock.seconds * 7.7).fract());
        }
    };
    if foe.is_some() {
        state.working = false;
        state.seconds = 0.0;
        *highlight.1 = Visibility::Hidden;
        if hands.controls.mine || finger.is_some() {
            blow(&mut state, &mut hands.sounds, &mut hands.condition.stamina);
        }
        return;
    }
    let hit = ray.and_then(|(o, d)| {
        raycast(o.to_array(), d.to_array(), REACH, |x, y, z| {
            blocks.0.block(x, y, z).is_some_and(|b| !b.is_free())
        })
    });
    // A part of a building in front of the blocks: doors open, things go in front of it.
    let part = ray.and_then(|(o, d)| {
        let (o, d) = (o.to_array(), d.to_array());
        let part = blocks.0.parts().hit(o, d, REACH)?;
        let behind = hit.and_then(|(cell, _)| cell_distance(cell, o, d)).is_none_or(|far| part.far < far);
        let mut p = Look { eye: o, dir: d, ground: None, paint: 0, turn: 0 }.point(part.far);
        p[part.side.0] += 0.05 * part.side.1 as f32;
        behind.then_some((part, p.map(|v| v.floor() as i32)))
    });
    if let Some((part, free)) = part {
        (state.working, state.target, state.seconds) = (false, None, 0.0);
        *highlight.1 = Visibility::Hidden;
        if used && part.part.kind.is_door() {
            if let Some(door) = blocks.0.parts_mut().0.get_mut(&part.slot) {
                door.open = !door.open;
            }
            hands.sounds.play(Sound::Place);
        } else if used {
            use_item(&mut hands, Some((free, free)), &mut blocks.0, &mut terrain, &mut state);
        }
        return;
    }
    let target = hit.map(|(block, _)| block);
    let mining = hands.controls.mine || hands.controls.hold_at.is_some();
    state.working = mining && target.is_some();
    if mining && target.is_none() {
        blow(&mut state, &mut hands.sounds, &mut hands.condition.stamina);
    }

    if used {
        use_item(&mut hands, hit, &mut blocks.0, &mut terrain, &mut state);
    }

    if target != state.target || !mining {
        state.seconds = 0.0;
    }
    state.target = target;
    let (tf, vis, mat) = &mut *highlight;
    let Some(t) = target else {
        **vis = Visibility::Hidden;
        return;
    };
    **vis = Visibility::Inherited;
    tf.translation = Vec3::new(t[0] as f32 + 0.5, t[1] as f32 + 0.5, t[2] as f32 + 0.5);

    let block = blocks.0.block(t[0], t[1], t[2]).unwrap_or_default();
    let need = block.seconds_with(hands.hotbar.held(&hands.bag));
    let skill = block.tool().map(Skill::from);
    let tool = match hands.bag.items.slots[hands.hotbar.selected] {
        Some((Item::Tool(t, stuff), _)) if block.tool() == Some(t) => stuff.speed(),
        _ => 1.0,
    };
    let speed = hands.condition.needs.strength()
        * state.factor
        * tool
        * skill.map_or(1.0, |s| hands.bag.skills.factor(s));
    if mining && need.is_some() {
        if state.rest == 0.0 {
            state.rest = 0.26;
            state.slips = miss;
            let (sound, volume, pitch) =
                if miss { (Sound::Swish, 0.5, 1.3) } else { (Sound::Step(block.stuff()), 0.9, 0.8) };
            hands.sounds.play_as(sound, volume, pitch);
        }
        if !state.slips {
            state.seconds += clock.dt * speed;
        }
    }
    let progress = need.map_or(0.0, |n| (state.seconds / n).min(1.0));
    if let Some(mut m) = materials.get_mut(&mat.0) {
        m.base_color = Color::srgba(0.0, 0.0, 0.0, 0.15 + 0.5 * progress);
    }
    if progress >= 1.0 {
        // Nothing is lost: with a full bag the block stays.
        if hands.bag.items.add(Item::Block(block.drops()), 1) > 0 {
            hands.console.say("Die Tasche ist voll".into());
            state.seconds = 0.0;
            return;
        }
        if let (Some(skill), Some(work)) = (skill, need) {
            hands.bag.practise(skill, work, &mut hands.console);
        }
        if let Some(i) = blocks.0.vault_at(t)
            && hands.tale.story.side_deed_is_new(Deed::Vault(i))
            && matches!(block, Block::Nightstone | Block::Runestone)
        {
            hands.tale.deeds.push(Deed::Vault(i));
            hands.sounds.play(Sound::LevelUp);
            hands.console.say(INSCRIPTIONS[i].into());
        }
        let others = blocks.0.bed_partner(t).into_iter().chain(blocks.0.board_at(t));
        for part in others.filter(|c| *c != t).chain([t]).collect::<Vec<_>>() {
            for cell in blocks.0.dig(part) {
                terrain.changed(cell);
            }
        }
        if block == Block::Wood {
            hands.loose.check(&blocks.0, [t[0], t[2]], clock.seconds);
        }
        state.seconds = 0.0;
        state.broken += 1;
        hands.sounds.play(Sound::Break(block.stuff()));
        let [r, g, b] = block.srgb();
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::from_length(0.6))),
            MeshMaterial3d(materials.add(Color::srgb_u8(r, g, b))),
            Transform::from_translation(tf.translation),
            NotShadowCaster,
            Pop(0.0),
        ));
    }
}

/// The animal in reach that the player points at.
fn critter_at(hands: &Hands, blocks: &Blocks, o: [f32; 3], d: [f32; 3]) -> Option<(Entity, f32)> {
    let near = hands.critters.iter().filter_map(|(e, c)| Some((c.0.hit_by(o, d)?, e)));
    let (far, e) = near.min_by(|a, b| a.0.total_cmp(&b.0))?;
    let clear = raycast(o, d, far, |x, y, z| blocks.solid(x, y, z)).is_none()
        && blocks.0.parts().hit(o, d, far).is_none();
    (far < REACH && clear).then_some((e, far))
}

/// Gives a berry from the hand, or tells that berries are welcome.
fn feed(commands: &mut Commands, hands: &mut Hands, e: Entity) {
    let held = hands.hotbar.held(&hands.bag) == Some(Item::Berries);
    let Ok((_, mut critter)) = hands.critters.get_mut(e) else { return };
    let animal = &mut critter.0;
    let name = animal.species.traits().name;
    if animal.species.game().is_some() {
        let words = if hands.bag.items.count(Item::Knife) > 0 {
            "zu weit weg. Schleich dich an und schlag zu"
        } else {
            "lässt sich nicht füttern. Für die Jagd brauchst du ein Jagdmesser"
        };
        hands.console.say(format!("{name}: {words}"));
        return;
    }
    if !held {
        hands.console.say(format!("{name}: mag Beeren"));
        return;
    }
    if !animal.tame {
        hands.console.say(format!("{name}: vertraut dir jetzt und begleitet dich"));
    }
    animal.feed();
    hands.critter_parts.hearts(commands, animal);
    hands.bag.items.take_one(hands.hotbar.selected);
    let (voice, speed, volume) = animal.species.voice();
    hands.sounds.play_as(Sound::Eat, 0.7, 1.3);
    hands.sounds.play_as(voice, volume, speed * 1.08);
}

impl Hands<'_, '_> {
    /// Only who has the knife can hit game, and nobody any other animal.
    fn hunts(&self, e: Entity) -> bool {
        self.bag.items.count(Item::Knife) > 0 && self.critters.get(e).is_ok_and(|(_, c)| c.0.is_prey())
    }

    /// Of a blow with the thing in the hand.
    fn damage(&self, heavy: bool) -> f32 {
        let held = self.bag.items.slots[self.hotbar.selected].map(|(item, _)| item);
        let strength = self.condition.needs.force()
            * self.condition.stamina.force()
            * if heavy { HEAVY_FORCE } else { 1.0 };
        Item::damage(held) * self.bag.skills.factor(Skill::Fighting) * strength
    }
}

/// The same as `strike` for game: what falls gives meat.
fn hunt(commands: &mut Commands, hands: &mut Hands, e: Entity, heavy: bool) -> Option<bool> {
    let damage = hands.damage(heavy);
    let (_, mut critter) = hands.critters.get_mut(e).ok()?;
    let animal = &mut critter.0;
    let (species, (_, meat, n)) = (animal.species, animal.species.game()?);
    let furious = animal.is_furious();
    let last = animal.hurt(damage);
    let (voice, speed, volume) = species.voice();
    hands.sounds.play(Sound::Blow);
    hands.sounds.play_as(voice, volume, speed * 1.2);
    hands.bag.practise(Skill::Fighting, damage / 8.0, &mut hands.console);
    commands.entity(e).insert(Hurt(1.0));
    if last {
        commands.entity(e).remove::<Critter>().insert(Killed(0.0));
        // Only what fought back is a victory.
        if furious {
            hands.condition.needs.triumph();
        }
        let lost = hands.bag.items.add(meat, n);
        let bag = if lost > 0 { ". Die Tasche ist voll" } else { "" };
        hands.console.say(format!("{} erlegt, {}x {}{bag}", species.traits().name, n - lost, meat.name()));
    }
    Some(last)
}

/// One blow with whatever is in the hand lands; tells whether it was the last one, or None if the
/// creature got away.
fn strike(
    commands: &mut Commands,
    hands: &mut Hands,
    foe: Entity,
    at: Vec3,
    now: f32,
    heavy: bool,
) -> Option<bool> {
    let damage = hands.damage(heavy);
    let Hands { beasts, bag, player, console, sounds, parts, land, condition, .. } = hands;
    let (e, mut beast, mut motion) = beasts.get_mut(foe).ok()?;
    let c = &mut beast.0;
    let hit = c.hurt(damage, player.body.pos, heavy);
    let last = hit.last;
    motion.flash = if hit.blocked { 0.3 } else { 1.0 };
    sounds.play(Sound::Blow);
    use bricks_world::creatures::Kind;
    // What it is made of can be heard.
    let (sound, volume, speed) = match c.kind {
        _ if hit.blocked => (Sound::Glass, 0.6, 2.4),
        Kind::Toad => (Sound::Splash, 0.35, 1.7),
        Kind::Crawler => (Sound::Break(Stuff::Wood), 0.7, 1.3),
        Kind::Crab => (Sound::Break(Stuff::Stone), 0.6, 1.7),
        Kind::Shade => (Sound::Break(Stuff::Snow), 0.7, 0.7),
        Kind::Golem => (Sound::Break(Stuff::Stone), 0.8, 0.9),
        Kind::Hooded => (Sound::Break(Stuff::Snow), 0.7, 0.9),
        Kind::Spirit => (Sound::Splash, 0.5, 1.2),
    };
    sounds.play_as(sound, volume, speed);
    parts.burst(
        commands,
        c,
        at,
        match hit {
            _ if last => 24,
            _ if hit.blocked => 3,
            _ if heavy => 16,
            _ => 9,
        },
    );
    if !hit.blocked {
        bag.practise(Skill::Fighting, damage / 8.0, console);
    }
    if last {
        sounds.play(Sound::Defeat);
        condition.needs.triumph();
        land.0.beaten([c.body.pos[0], c.body.pos[2]], now);
        commands.entity(e).remove::<Beast>().insert(Falling(c.clone(), 0.0));
        let mut message = format!("{} besiegt", c.name());
        let luck = hash2(0x10C, (now * 60.0) as i32, (c.body.pos[0] * 977.0) as i32);
        for (item, n) in c.drops(luck) {
            bag.items.add(item, n);
            message += &format!(", {n}x {}", item.name());
        }
        console.say(message);
    }
    Some(last)
}

/// The crosshair turns red when a creature is in reach, and a cross flashes up for every hit, a word for a miss.
fn marks(
    clock: Res<crate::testhook::SimClock>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut state: ResMut<Mining>,
    mut crosshair: Single<&mut TextColor, With<Crosshair>>,
    mark: Single<
        (&mut Text, &mut TextFont, &mut TextColor, &mut Node, &mut Visibility),
        (With<HitMark>, Without<Crosshair>),
    >,
) {
    let near = if state.in_reach { Color::srgb(1.0, 0.3, 0.2) } else { Color::srgba(1.0, 1.0, 1.0, 0.8) };
    crosshair.set_if_neq(TextColor(near));
    let (mut text, mut font, mut color, mut node, mut visible) = mark.into_inner();
    let (left, at, kind) = state.mark;
    visible.set_if_neq(if left > 0.0 { Visibility::Inherited } else { Visibility::Hidden });
    if left > 0.0 {
        let at = at.unwrap_or(window.size() / 2.0);
        let (word, size, corner, c) = match kind {
            Mark::Hit => ("×", 46.0, Vec2::new(13.0, 30.0), Color::WHITE),
            Mark::Last => ("×", 46.0, Vec2::new(13.0, 30.0), Color::srgb(1.0, 0.25, 0.15)),
            Mark::Miss => ("daneben", 17.0, Vec2::new(33.0, 42.0), Color::srgb(0.8, 0.72, 1.0)),
        };
        text.set_if_neq(Text::new(word));
        font.set_if_neq(TextFont::from_font_size(size));
        (node.left, node.top) = (Val::Px(at.x - corner.x), Val::Px(at.y - corner.y));
        color.0 = c.with_alpha((left / MARK_SECONDS).min(1.0));
        state.mark.0 -= clock.dt;
    }
}

/// What Fenn painted: a door opens or is only paint, faded pictures want colour. False: nothing to do here.
fn look_at_picture(hands: &mut Hands, at: [i32; 3], world: &mut World, terrain: &mut Terrain) -> bool {
    let Some(canvas) = world.picture(at) else { return false };
    match canvas.picture {
        Picture::Door(HANDS) => {
            hands.sounds.play_as(Sound::Break(Stuff::Stone), 0.9, 0.6);
            hands.sounds.play(Sound::LevelUp);
            world.open_door(canvas.cell).into_iter().for_each(|c| terrain.changed(c));
        }
        Picture::Door(_) => {
            hands.sounds.play(Sound::Step(Stuff::Stone));
            hands.console.say("Nur gemalt. Wie viele Hände müssten es sein?".into());
        }
        Picture::Memory(i) if hands.tale.story.painted & 1 << i == 0 => {
            const COLOUR: Item = Item::Block(Block::Glowcap);
            if hands.bag.items.count(COLOUR) == 0 {
                hands
                    .console
                    .say("Das Bild ist verblasst. Mit einem Leuchtpilz könntest du es nachmalen".into());
            } else {
                hands.bag.items.remove(COLOUR, 1);
                hands.tale.story.painted |= 1 << i;
                hands.sounds.play(Sound::Pick);
                hands.sounds.play(Sound::Craft);
                hands.console.say(MEMORIES[i].into());
            }
        }
        _ => return false,
    }
    true
}

/// Right click or tap: use what is there (workbench, berries, bed), otherwise what is in the hand.
fn use_item(
    hands: &mut Hands,
    hit: Option<([i32; 3], [i32; 3])>,
    world: &mut World,
    terrain: &mut Terrain,
    state: &mut Mining,
) {
    if let Some((at @ [x, y, z], _)) = hit {
        if look_at_picture(hands, at, world, terrain) {
            return;
        }
        if world.is_hammer(at)
            && hands.bag.items.count(Item::StarHammer) > 0
            && hands.tale.story.wants_ore()
            && hands.bag.items.count(ORE.0) < ORE.1
        {
            if hands.bag.items.add(ORE.0, ORE.1) == 0 {
                hands.sounds.play(Sound::Pick);
                hands.console.say("Aus dem gefallenen Stern bricht ein Stück Sternerz".into());
            } else {
                hands.console.say("Die Tasche ist voll".into());
            }
            return;
        }
        if world.is_hammer(at) && hands.bag.items.count(Item::StarHammer) == 0 {
            if hands.bag.items.add(Item::StarHammer, 1) > 0 {
                hands.console.say("Die Tasche ist voll".into());
                return;
            }
            hands.tale.deeds.push(Deed::Hammer);
            hands.sounds.play(Sound::LevelUp);
            hands.console.say(
                "Du hast den Sternhammer. Er zerbricht Nachtstein, den schwarzen Stein der alten Bauten"
                    .into(),
            );
            return;
        }
        match world.block(x, y, z) {
            Some(b) if matches!(b, Block::Workbench | Block::Grill) || b.oven_back().is_some() => {
                return hands.bag.set_open(true, &mut hands.cursor);
            }
            Some(plant) if plant.harvest().is_some() => {
                let (item, least, rest) = plant.harvest().unwrap();
                let n = least + (hash2(world.changes, x, z) * (least + 1) as f32) as u32;
                if hands.bag.items.add(item, n) < n && world.set(x, y, z, rest) {
                    terrain.changed(at);
                    hands.sounds.play(Sound::Pick);
                    let words = match (item, n) {
                        (Item::Apple, 1) => "Apfel, morgen wachsen",
                        (Item::Apple, _) => "Äpfel, morgen wachsen",
                        (Item::Carrot, 1) => "Karotte, morgen wachsen",
                        (Item::Carrot, _) => "Karotten, morgen wachsen",
                        (Item::Block(_), _) => "Getreide, in zwei Tagen wächst",
                        _ => "Beeren, morgen wachsen",
                    };
                    let new = if matches!(item, Item::Block(_)) { "neues" } else { "neue" };
                    hands.console.say(format!("{n} {words} {new}"));
                }
                return;
            }
            Some(Block::BedHead | Block::BedFoot) => {
                let Hands { condition, day, console, sounds, tale, .. } = hands;
                match condition.sleep(day) {
                    Ok(()) => {
                        sounds.play(Sound::Sleep);
                        tale.deeds.push(Deed::Slept);
                        console.say("Guten Morgen!".into());
                    }
                    Err(problem) => {
                        // Tells what residents would miss here.
                        let home = world.home(feet(at, y as f32), &[]).map(|h| h.text());
                        console.say(format!("{problem}. {}", home.unwrap_or_default()));
                    }
                }
                return;
            }
            Some(b) if let Some(i) = SEALS.iter().position(|s| *s == b) => {
                // Those in the gate stay there.
                let gate = world.ruin_at([x as f32, z as f32]).is_some_and(|r| r.site == Site::Gate);
                if !gate && world.set(x, y, z, Block::Air) {
                    terrain.changed(at);
                    hands.tale.story.seals |= 1 << i;
                    hands.sounds.play(Sound::LevelUp);
                    let words = hands.tale.story.trace(i, &Generator::new(world.generator.seed, 0));
                    hands.console.say(words);
                }
                return;
            }
            Some(Block::Nightstone | Block::Runestone)
                if world.ruin_at([x as f32, z as f32]).is_some_and(|r| r.site == Site::Gate) =>
            {
                let set = world.set_seals(hands.tale.story.seals);
                if !set.is_empty() {
                    hands.sounds.play(Sound::Place);
                    hands.sounds.play(Sound::LevelUp);
                    set.into_iter().for_each(|c| terrain.changed(c));
                } else if hands.tale.story.seals != 7 {
                    hands
                        .console
                        .say("Schwarzer Stein, und darin runde Fassungen. Hier fehlen Siegel".into());
                }
                return;
            }
            Some(Block::Board) => {
                if hands.tale.story.wreck.has_bell() && world.generator.world >= 0 {
                    hands.sounds.play(Sound::ShipBell);
                }
                return;
            }
            Some(Block::Darkflame) => {
                hands.sounds.play(Sound::Sleep);
                hands.tale.deeds.push(Deed::Flame);
                return;
            }
            _ => {}
        }
    }
    let slot = hands.hotbar.selected;
    match hands.bag.items.slots[slot] {
        Some((Item::Boat, _)) => match hands.ship.launch(&hands.player, world) {
            Ok(()) => {
                hands.bag.items.take_one(slot);
                hands.sounds.play(Sound::Splash);
                hands.console.say("Einsteigen: B oder Knopf \"Boot\"".into());
            }
            Err(problem) => hands.console.say(problem),
        },
        Some((Item::Rake, _)) => {
            let Some((at, _)) = hit else { return };
            match world.rake(at) {
                Ok(()) => {
                    terrain.changed(at);
                    hands.sounds.play(Sound::Break(Stuff::Grass));
                }
                Err(problem) => hands.console.say(problem.into()),
            }
        }
        Some((item, _)) if item.food().is_some() => {
            let full = item.food().is_some_and(|f| !hands.condition.needs.eat(f, item.strengthens()));
            if full {
                hands.console.say("Du bist satt".into());
            } else {
                hands.bag.items.take_one(slot);
                hands.sounds.play(Sound::Eat);
            }
        }
        Some((Item::RawHare | Item::RawVenison | Item::RawBoar, _)) => {
            hands.console.say("Roh isst du das nicht. Auf einem Grill wird es ein Braten".into());
        }
        Some((Item::Block(block), _)) => {
            let Some((_, free)) = hit else { return };
            let (dx, dz) = (-hands.player.yaw.sin(), -hands.player.yaw.cos());
            let ahead = if dx.abs() > dz.abs() { [dx.signum() as i32, 0] } else { [0, dz.signum() as i32] };
            let cells = match block {
                // Away from the player, who stands at the foot.
                Block::BedHead => {
                    let [dx, dz] = ahead;
                    vec![(free, Block::BedFoot), ([free[0] + dx, free[1], free[2] + dz], Block::BedHead)]
                }
                Block::Board => {
                    let Some(cells) = world.board_cells(free, ahead) else {
                        let words = "Die Wandtafel braucht eine freie Wand, 4 Blöcke breit und 2 hoch";
                        return hands.console.say(words.into());
                    };
                    cells.into_iter().map(|c| (c, block)).collect()
                }
                // Bears berries the next morning.
                Block::BerryBush => vec![(free, Block::PickedBush)],
                Block::Wheat => vec![(free, Block::WheatSprout)],
                // The front to the player.
                Block::Oven => vec![(free, Block::oven(ahead))],
                _ => vec![(free, block)],
            };
            let fits = |&([x, y, z], b): &([i32; 3], Block)| {
                world.block(x, y, z).is_some_and(|b| b.is_free())
                    && !(b.is_solid() && hands.player.body.overlaps([x, y, z]))
            };
            if !cells.iter().all(fits) {
                return;
            }
            let [x, y, z] = free;
            if (block.is_crop() || block == Block::BerryBush)
                && let Err(problem) = world.can_grow(free, block)
            {
                return hands.console.say(problem.into());
            }
            if block == Block::SkyTree
                && (world.has_roof([x as f32 + 0.5, y as f32 - 1.0, z as f32 + 0.5])
                    || !world.block(x, y - 1, z).is_some_and(|b| b.is_cube()))
            {
                hands.console.say("Ein Himmelsbaum braucht festen Boden und freien Himmel über sich".into());
                return;
            }
            for (cell @ [x, y, z], b) in cells {
                world.set(x, y, z, b);
                terrain.changed(cell);
            }
            hands.bag.items.take_one(slot);
            state.placed += 1;
            hands.sounds.play(Sound::Place);
            hands.tale.deeds.push(Deed::Built(block));
            if block == Block::SkyTree {
                hands.sounds.play(Sound::LevelUp);
                let below = world.generator.world < 0;
                let words = if below {
                    "Der Himmel reißt auf. Hier ist es jetzt friedlich"
                } else {
                    "Ein schöner Baum. Gebraucht wird er unten"
                };
                hands.console.say(words.into());
            }
        }
        _ => {}
    }
}

fn pop(
    mut commands: Commands,
    clock: Res<crate::testhook::SimClock>,
    mut pops: Query<(Entity, &mut Pop, &mut Transform)>,
) {
    for (e, mut p, mut tf) in &mut pops {
        p.0 += clock.dt;
        let t = p.0 / POP_SECONDS;
        if t >= 1.0 {
            commands.entity(e).despawn();
            continue;
        }
        // Hop up 0.5 m and shrink to nothing.
        tf.translation.y += clock.dt * 3.0 * (1.0 - t);
        tf.scale = Vec3::splat(1.0 - t);
    }
}
