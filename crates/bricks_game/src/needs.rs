//! Hunger and unease of the player: what is around, the bars above the item bar, sleep and the
//! berries that grow again every morning.

use bevy::prelude::*;
use bricks_world::needs::{Effect, FULL, Surroundings};
use bricks_world::stamina::Stamina;
use bricks_world::story::Deed;
use bricks_world::{Block, Needs};

use crate::beasts::Beast;
use crate::critters::Critter;
use crate::fire::Flicker;
use crate::player::{Mode, Player};
use crate::residents::Neighbour;
use crate::save::Loaded;
use crate::sky::{DayTime, sun_direction};
use crate::style::{DIM, Icon, PANEL, RED, Style, TEXT, text as label};
use crate::testhook::SimClock;
use crate::ui::{Clickable, UiClick};
use crate::world::{Blocks, Terrain};

/// Light and warmth of a fire or torch reach this far.
const LIGHT_REACH: f32 = 9.0;
/// So near friends calm down and creatures alarm.
const FRIENDS_REACH: f32 = 8.0;
const FOES_REACH: f32 = 14.0;
/// Metres below the surface from which a roofed place is a cave.
const DEEP: f32 = 6.0;
/// The picture comes back this slowly after sleeping.
const WAKE_SECONDS: f32 = 2.5;
const WAKE_HOUR: f32 = 6.5;

#[derive(Resource, Default)]
pub struct Condition {
    pub needs: Needs,
    pub stamina: Stamina,
    /// 1 = eyes closed, 0 = awake.
    pub eyelids: f32,
    /// Speed on foot, less in mud.
    pub mired: f32,
}

impl Condition {
    /// Skip the night in a bed. Returns the reason if that is not possible.
    pub fn sleep(&mut self, day: &mut DayTime) -> Result<(), &'static str> {
        if (WAKE_HOUR..19.0).contains(&day.hours) {
            return Err("Schlafen geht erst ab 19 Uhr");
        }
        day.hours = WAKE_HOUR;
        self.needs.sleep();
        self.eyelids = 1.0;
        Ok(())
    }
}

/// Which value a bar shows.
#[derive(Component, Clone, Copy)]
pub enum Gauge {
    Life,
    Breath,
    Food,
    Unease,
}

impl Gauge {
    pub const ALL: [(Gauge, &str, Color); 4] = [
        (Gauge::Life, "Leben", Color::srgb(1.0, 0.36, 0.4)),
        (Gauge::Breath, "Ausdauer", Color::srgb(0.45, 0.9, 0.5)),
        (Gauge::Food, "Satt", Color::srgb(1.0, 0.7, 0.3)),
        (Gauge::Unease, "Unbehagen", Color::srgb(0.68, 0.56, 1.0)),
    ];

    pub fn icon(self) -> Icon {
        match self {
            Gauge::Life => Icon::Heart,
            Gauge::Breath => Icon::Bolt,
            Gauge::Food => Icon::Berry,
            Gauge::Unease => Icon::Moon,
        }
    }

    pub fn of(self, condition: &Condition) -> f32 {
        let needs = &condition.needs;
        match self {
            Gauge::Breath => condition.stamina.left,
            Gauge::Life => needs.life,
            Gauge::Food => needs.food,
            Gauge::Unease => needs.unease,
        }
    }
}

#[derive(Component)]
struct Eyelids;

pub struct NeedsPlugin;

impl Plugin for NeedsPlugin {
    fn build(&self, app: &mut App) {
        let needs = app.world().resource::<Loaded>().0.needs;
        app.insert_resource(Condition { needs, mired: 1.0, ..default() })
            .add_systems(Startup, spawn)
            .add_systems(Update, (live, morning, meadow, show, warn));
    }
}

fn spawn(mut commands: Commands) {
    let size = Val::Percent(100.0);
    commands.spawn((
        Node { position_type: PositionType::Absolute, width: size, height: size, ..default() },
        BackgroundColor(Color::NONE),
        GlobalZIndex(20),
        Eyelids,
    ));
}

/// A new effect explains itself for this long; later a tap on its symbol does.
const EXPLAIN_SECONDS: f32 = 9.0;

/// The symbol of something that weakens or strengthens the player, and how long its words are still shown.
#[derive(Component)]
struct Warning(Effect, f32);

#[derive(Component)]
struct WarningText;

/// Symbols above the bars, hidden while there is nothing to warn of.
pub fn spawn_effects(root: &mut ChildSpawnerCommands, style: &Style) {
    root.spawn(Node { column_gap: Val::Px(6.0), ..default() }).with_children(|row| {
        for effect in Effect::ALL {
            let strong = effect == Effect::Starving;
            let chip = Node {
                display: Display::None,
                align_items: AlignItems::Center,
                column_gap: Val::Px(8.0),
                padding: UiRect::all(Val::Px(5.0)),
                border: UiRect::all(Val::Px(1.5)),
                border_radius: BorderRadius::all(Val::Px(18.0)),
                ..default()
            };
            let (color, icon) = match effect {
                Effect::Starving => (RED, Icon::Core),
                Effect::Hungry => (crate::style::GOLD, Icon::Core),
                Effect::Uneasy => (Gauge::ALL[3].2, Icon::Moon),
                Effect::Strong => (Color::srgb(0.45, 0.85, 0.4), Icon::Bolt),
            };
            row.spawn((
                chip,
                BackgroundColor(PANEL.with_alpha(0.8)),
                BorderColor::all(color.with_alpha(0.7)),
                Clickable,
                Warning(effect, 0.0),
                Name::new(format!("effect:{effect:?}")),
            ))
            .with_children(|chip| {
                let size = Val::Px(24.0);
                let node = Node { width: size, height: size, flex_shrink: 0.0, ..default() };
                chip.spawn((node, style.icon(icon, strong)));
                let words = Node {
                    display: Display::None,
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::right(Val::Px(8.0)),
                    ..default()
                };
                chip.spawn((words, WarningText)).with_children(|t| {
                    let [name, what] = effect.text();
                    t.spawn(label(name, 13.0, TEXT));
                    t.spawn(label(what, 11.0, DIM));
                });
            });
        }
    });
}

fn warn(
    clock: Res<SimClock>,
    condition: Res<Condition>,
    click: Res<UiClick>,
    mut chips: Query<(Entity, &mut Warning, &mut Node, &Children), Without<WarningText>>,
    mut words: Query<&mut Node, With<WarningText>>,
) {
    let now = condition.needs.effects();
    for (e, mut warning, mut node, children) in &mut chips {
        let on = now.contains(&warning.0);
        let display = if on { Display::Flex } else { Display::None };
        let left = match () {
            _ if !on => 0.0,
            _ if node.display != display => EXPLAIN_SECONDS,
            _ if click.0 == Some(e) => {
                if warning.1 > 0.0 {
                    0.0
                } else {
                    EXPLAIN_SECONDS
                }
            }
            _ => (warning.1 - clock.dt).max(0.0),
        };
        if warning.1 != left {
            warning.1 = left;
        }
        if node.display != display {
            node.display = display;
        }
        let display = if left > 0.0 { Display::Flex } else { Display::None };
        for &child in children {
            if let Ok(mut node) = words.get_mut(child)
                && node.display != display
            {
                node.display = display;
            }
        }
    }
}

/// The bars, as part of the item bar's column.
pub fn spawn_gauges(root: &mut ChildSpawnerCommands, style: &Style) {
    root.spawn(Node { column_gap: Val::Px(14.0), ..default() }).with_children(|row| {
        for (gauge, _, color) in Gauge::ALL {
            row.spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(5.0), ..default() })
                .with_children(|g| {
                    let size = Val::Px(17.0);
                    g.spawn((
                        Node { width: size, height: size, flex_shrink: 0.0, ..default() },
                        style.icon(gauge.icon(), false),
                    ));
                    let bar = |width| Node {
                        width,
                        height: Val::Px(5.0),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    };
                    g.spawn((bar(Val::Px(72.0)), BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.5))))
                        .with_children(|b| {
                            b.spawn((bar(Val::Percent(0.0)), BackgroundColor(color), gauge));
                        });
                });
        }
    });
}

fn live(
    clock: Res<SimClock>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    day: Res<DayTime>,
    lights: Query<(&GlobalTransform, &InheritedVisibility), With<Flicker>>,
    beasts: Query<&Beast>,
    critters: Query<&Critter>,
    neighbours: Query<(&GlobalTransform, &InheritedVisibility), With<Neighbour>>,
    mut condition: ResMut<Condition>,
) {
    if clock.dt <= 0.0 || player.mode == Mode::Fly {
        return;
    }
    let at = Vec3::from(player.body.pos);
    let near = |(tf, visible): (&GlobalTransform, &InheritedVisibility), reach: f32| {
        visible.get() && tf.translation().distance(at) < reach
    };
    let close = |pos: [f32; 3], reach: f32| at.distance(pos.into()) < reach;
    let ground = blocks.0.generator.column(at.x.floor() as i32, at.z.floor() as i32);
    let roof = blocks.0.has_roof(player.body.pos);
    let around = Surroundings {
        world: blocks.0.generator.world,
        cave: roof && at.y < ground.height as f32 - DEEP,
        foe: beasts.iter().any(|b| close(b.0.body.pos, FOES_REACH))
            || critters.iter().any(|c| c.0.is_furious() && close(c.0.body.pos, FOES_REACH)),
        company: neighbours.iter().any(|n| near(n, FRIENDS_REACH))
            || critters.iter().any(|c| c.0.tame && close(c.0.body.pos, FRIENDS_REACH)),
        peace: blocks.0.peace.depth([at.x, at.z]) > 0.0,
        night: sun_direction(day.hours).y < 0.0,
        // The boat has a lantern.
        light: player.mode == Mode::Boat || lights.iter().any(|l| near(l, LIGHT_REACH)),
        roof,
        cold: ground.biome.is_cold(),
    };
    condition.needs.step(clock.dt, &around);
}

/// Every sunrise, also after sleeping, picked bushes bear again.
fn morning(
    day: Res<DayTime>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut tale: ResMut<crate::quests::Tale>,
    mut was: Local<Option<bool>>,
) {
    let light = (6.0..18.0).contains(&day.hours);
    if was.replace(light) == Some(false) && light {
        for cell @ [x, y, z] in blocks.0.regrow() {
            // Only a sapling becomes a trunk.
            if blocks.0.block(x, y, z) == Some(Block::Wood) && !tale.story.has(Deed::Grown) {
                tale.deeds.push(Deed::Grown);
            }
            terrain.changed(cell);
        }
    }
}

/// Grass spreads over bare earth while the sun shines.
fn meadow(
    clock: Res<SimClock>,
    day: Res<DayTime>,
    mut blocks: ResMut<Blocks>,
    mut terrain: ResMut<Terrain>,
    mut last: Local<u64>,
) {
    let turn = (clock.seconds * 10.0) as u64;
    if std::mem::replace(&mut *last, turn) != turn && sun_direction(day.hours).y > 0.0 {
        for cell in blocks.0.spread_grass(turn) {
            terrain.shed(cell);
        }
    }
}

fn show(
    time: Res<Time<Real>>,
    mut condition: ResMut<Condition>,
    mut eyelids: Single<&mut BackgroundColor, With<Eyelids>>,
    mut gauges: Query<(&Gauge, &mut Node, &mut BackgroundColor), Without<Eyelids>>,
) {
    if condition.eyelids > 0.0 {
        condition.eyelids = (condition.eyelids - time.delta_secs().min(0.1) / WAKE_SECONDS).max(0.0);
        eyelids.0 = Color::srgba(0.0, 0.0, 0.02, (condition.eyelids * 1.5).min(1.0));
    }
    // A hit flashes red.
    let pain = (1.0 - condition.needs.unhurt / 0.4).max(0.0) * 0.35;
    if condition.eyelids <= 0.0 {
        eyelids.set_if_neq(BackgroundColor(Color::srgba(0.7, 0.0, 0.0, pain)));
    }
    for (gauge, mut node, mut color) in &mut gauges {
        if let Gauge::Breath = gauge {
            // Pale while out of breath.
            let strong = if condition.stamina.winded { 0.35 } else { 1.0 };
            let full = Gauge::ALL[1].2;
            color.set_if_neq(BackgroundColor(full.with_alpha(strong)));
        }
        let width = Val::Percent((gauge.of(&condition) / FULL * 100.0).round());
        if node.width != width {
            node.width = width;
        }
    }
}
