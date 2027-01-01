//! Command console, opened with "/" or its button. Suggestions can also be tapped, so it works
//! on phones without a keyboard. The commands themselves are in `bricks_world::console`.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::Story;
use bricks_world::animals::Animal;
use bricks_world::console::{Command, Input, choose, complete, help, options, parse};
use bricks_world::creatures::{Creature, STRONG_WORLD};
use bricks_world::residents::Who;
use bricks_world::showcase;
use bricks_world::story::{Deed, SIDES, Side};
use bricks_world::wreck::{DEEP, SHIP};

use crate::beasts::BeastParts;
use crate::boat::Ship;
use crate::config::Settings;
use crate::critters::CritterParts;
use crate::fire::FireParts;
use crate::guests::Evening;
use crate::inventory::Bag;
use crate::mining::Mining;
use crate::needs::Condition;
use crate::perf::Perf;
use crate::player::Mode;
use crate::quests::Tale;
use crate::save::SaveState;
use crate::shapes::Wood;
use crate::sky::DayTime;
use crate::style::{self, ACCENT, DIM, FIELD, Icon, Style, TEXT, panel};
use crate::ui::{Clickable, UiClick, capture, release};
use crate::voice::Voice;
use crate::world::Travel;
use crate::worlds::Worlds;

/// Answers stay visible this long after the console closed.
const MESSAGE_SECONDS: f32 = 6.0;

#[derive(Resource, Default)]
pub struct Console {
    input: Input,
    pub open: bool,
    message: String,
    /// Real time at which the message disappears.
    until: f32,
    fresh: bool,
    /// The mouse was captured before the console opened.
    recapture: bool,
}

#[derive(Component)]
struct ConsoleButton;
#[derive(Component)]
struct Panel;
/// A suggested word that can be tapped.
#[derive(Component)]
struct Suggestion(&'static str);

pub struct ConsolePlugin;

impl Plugin for ConsolePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Console>()
            .add_systems(Startup, spawn)
            .add_systems(PreUpdate, read_keys.after(crate::pad::read).before(crate::ui::ui_click))
            .add_systems(Update, (tap, show).chain());
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>, style: Res<Style>) {
    if !settings.test || settings.menu {
        commands.spawn((style.corner(3, Icon::Console), ConsoleButton));
    }
    commands.spawn((
        panel(Node {
            position_type: PositionType::Absolute,
            // Below the status lines.
            top: Val::Px(62.0),
            left: Val::Px(6.0),
            max_width: Val::Percent(70.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::FlexStart,
            row_gap: Val::Px(4.0),
            padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
            ..default()
        }),
        GlobalZIndex(8),
        Visibility::Hidden,
        Clickable,
        Panel,
    ));
}

impl Console {
    /// Show a short message for a while.
    pub fn say(&mut self, message: String) {
        self.message = message;
        self.fresh = true;
    }

    fn set_open(&mut self, open: bool, cursor: &mut CursorOptions) {
        self.open = open;
        if open {
            self.input.line = "/".into();
            self.message.clear();
            self.recapture = release(cursor);
        } else if self.recapture {
            capture(cursor);
        }
    }
}

pub fn read_keys(
    mut events: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut console: ResMut<Console>,
    worlds: Res<Worlds>,
    mut commands: Commands,
) {
    if worlds.typing() {
        events.clear();
        return;
    }
    let was_open = console.open;
    for event in events.read().filter(|e| e.state.is_pressed()) {
        let c = &mut *console;
        if !c.open {
            // The character, not the key: on German keyboards it is Shift+7.
            if event.text.as_deref() == Some("/") {
                c.set_open(true, &mut cursor);
            }
            continue;
        }
        match &event.logical_key {
            Key::Enter => {
                let line = c.input.submit();
                commands.run_system_cached_with(run, line);
            }
            Key::Escape => c.set_open(false, &mut cursor),
            Key::Tab => c.input.line = complete(&c.input.line),
            Key::ArrowUp => c.input.browse(-1),
            Key::ArrowDown => c.input.browse(1),
            Key::Backspace => {
                c.input.line.pop();
            }
            _ => c.input.line.extend(event.text.iter().flat_map(|t| t.chars()).filter(|t| !t.is_control())),
        }
    }
    // Typing must not move the player or trigger other keys.
    if was_open || console.open {
        keys.reset_all();
    }
}

fn tap(
    click: Res<UiClick>,
    buttons: Query<(), With<ConsoleButton>>,
    suggestions: Query<&Suggestion>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut console: ResMut<Console>,
    mut commands: Commands,
) {
    let Some(e) = click.0 else { return };
    if buttons.contains(e) {
        let open = !console.open;
        console.set_open(open, &mut cursor);
    } else if let Ok(&Suggestion(word)) = suggestions.get(e) {
        let line = choose(&console.input.line, word);
        // The last word was chosen: run it, there may be no Enter key.
        if options(&line).is_empty() {
            console.input.line = line;
            let line = console.input.submit();
            commands.run_system_cached_with(run, line);
        } else {
            console.input.line = line;
        }
    }
}

fn run(
    In(line): In<String>,
    mut commands: Commands,
    mut console: ResMut<Console>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut mining: ResMut<Mining>,
    mut day: ResMut<DayTime>,
    mut ship: ResMut<Ship>,
    mut travel: Travel,
    (fire, wood, beasts, critters, mut tale): (
        Res<FireParts>,
        Res<Wood>,
        Res<BeastParts>,
        Res<CritterParts>,
        ResMut<Tale>,
    ),
    mut bag: ResMut<Bag>,
    mut condition: ResMut<Condition>,
    (mut save, mut voice, mut evening, perf): (ResMut<SaveState>, ResMut<Voice>, ResMut<Evening>, Res<Perf>),
) {
    let (world, player) = (&travel.blocks.0, &*travel.player);
    let [x, y, z] = player.body.pos;
    // A place in front of the player.
    let ahead = || {
        let to = [x - player.yaw.sin() * 4.0, z - player.yaw.cos() * 4.0];
        world.landing(to, 3.0).unwrap_or([to[0], y + 0.5, to[1]])
    };
    // Mistakes and help keep the console open.
    let (message, done) = match parse(&line) {
        Err(problem) => (problem, false),
        Ok(Command::Help) => (help(), false),
        Ok(Command::Perf) => (
            if perf.toggle() { "Messung läuft, mit /perf endet sie" } else { "Messung beendet" }.into(),
            true,
        ),
        Ok(Command::SpawnBoat) => match ship.place(player, world) {
            Ok(()) => ("Boot liegt im Wasser. Einsteigen: B oder Knopf \"Boot\"".into(), true),
            Err(problem) => (problem, false),
        },
        Ok(Command::SpawnFire) => {
            let ahead = [x - player.yaw.sin() * 2.5, z - player.yaw.cos() * 2.5];
            match world.landing(ahead, 3.0) {
                Some(p) => {
                    fire.spawn(&mut commands, &wood, p.into(), world.generator.world);
                    ("Lagerfeuer brennt (wird nicht gespeichert)".into(), true)
                }
                None => ("Hier ist kein Platz am Boden".into(), false),
            }
        }
        Ok(Command::New(seed)) => {
            let name = format!("Welt {}", crate::save::worlds().len() + 1);
            let seed = crate::save::create(&mut save, seed, name);
            (format!("Neue Welt mit Seed {seed} ..."), true)
        }
        Ok(Command::Respawn) => {
            travel.go_home();
            ("Zurück am Anfang".into(), true)
        }
        Ok(Command::Fly) => {
            let p = &mut *travel.player;
            let lands = p.mode == Mode::Fly;
            p.mode = if lands { Mode::Walk } else { Mode::Fly };
            p.body.vel = [0.0; 3];
            (if lands { "Gelandet" } else { "Du fliegst, mit /fly landest du wieder" }.into(), true)
        }
        Ok(Command::Showcase) => {
            let ([x, z], yaw) = showcase::ENTRANCE;
            travel.go(showcase::SHOWCASE, [x, z], None);
            (travel.player.yaw, travel.player.pitch) = (yaw, 0.05);
            ("Ausstellung, zurück mit /respawn".into(), true)
        }
        Ok(Command::Teleport(x, y, z)) => {
            let number = world.generator.world;
            travel.go(number, [x, z], y);
            (format!("Jetzt bei X {x} Z {z}"), true)
        }
        Ok(Command::World(n)) => {
            travel.go(n, [x, z], None);
            (format!("Welt {n:+}"), true)
        }
        Ok(Command::Food(v)) => {
            condition.needs.food = v;
            (format!("Satt: {v}"), true)
        }
        Ok(Command::Unease(v)) => {
            condition.needs.unease = v;
            (format!("Unbehagen: {v}"), true)
        }
        Ok(Command::Story(n)) => {
            tale.story = Story::after(n);
            (format!("{n} Briefe gefunden"), true)
        }
        Ok(Command::Marla(n)) => {
            tale.story.wreck = SHIP.after(n);
            (format!("{n} Fundstücke an Marlas Tafel"), true)
        }
        Ok(Command::Deep(n)) => {
            // The log book was found, or the last one stays closed.
            if tale.story.wreck.hung < 7 {
                tale.story.wreck = SHIP.after(7);
            }
            tale.story.deep = DEEP.after(n);
            tale.story.anchored = false;
            (format!("{n} Fundstücke an Marlas dunkler Tafel"), true)
        }
        Ok(Command::Iron(n)) => {
            tale.story.key = n > 0;
            tale.story.met &= !Who::Iron.bit();
            tale.story.met |= Who::Bolko.bit() | if n > 1 { Who::Iron.bit() } else { 0 };
            if n > 2 {
                tale.deeds.push(Deed::Ironwork);
            }
            let state =
                ["steht still", "sein Schlüssel ist gefunden", "ist aufgezogen", "hat das Eisenwerk erklärt"]
                    [n];
            (format!("Der andere Bolko: {state}"), true)
        }
        Ok(Command::Korbin(n)) => {
            use Deed::*;
            let all = [Grown, Rake, Grain, Carrots, Oven, Bread, Feast];
            let done = |s: &Side| all[..n.saturating_sub(1)].iter().any(|d| (s.goal)(*d));
            for (i, side) in SIDES.iter().enumerate().filter(|(_, s)| all.iter().any(|d| (s.goal)(*d))) {
                tale.story.sides = tale.story.sides & !(1 << i) | (done(side) as u32) << i;
            }
            tale.story.met &= !Who::Korbin.bit();
            tale.story.met |= if n > 0 { Who::Korbin.bit() } else { 0 };
            tale.story.signs = if n > 0 { 3 } else { 0 };
            (format!("Korbin: Stufe {n}"), true)
        }
        Ok(Command::Hunt(n)) => {
            use Deed::*;
            let all = [Knife, Grill, Hare, Venison, Boar, Supper];
            for (i, side) in SIDES.iter().enumerate() {
                if let Some(k) = all.iter().position(|d| (side.goal)(*d)) {
                    tale.story.sides = tale.story.sides & !(1 << i) | ((k + 1 < n) as u32) << i;
                }
            }
            // He is at home as soon as Bolko's mirror image can be found.
            tale.story.key = true;
            tale.story.met &= !Who::Hunter.bit();
            tale.story.met |= if n > 0 { Who::Hunter.bit() } else { 0 };
            (format!("Der untere Korbin: Stufe {n}"), true)
        }
        Ok(Command::Knut(who, n)) => {
            let first = if who == Who::Pirate { 3 } else { 0 };
            let story = &mut tale.story;
            story.linings &= if first == 0 { !7 } else { 7 };
            story.linings |= ((1 << n) - 1) << first;
            story.met = story.met & !who.bit() | if n > 0 { who.bit() } else { 0 };
            (format!("{}, Verkleidungen der Bootstruhe: {n}", who.person().name), true)
        }
        Ok(Command::SpawnCreature(kind)) => {
            let at = ahead();
            let number = world.generator.world;
            let creature = Creature::new(kind, number <= STRONG_WORLD, at, number, 1);
            let message = format!("{} erscheint", creature.name());
            beasts.spawn(&mut commands, creature, None);
            (message, true)
        }
        Ok(Command::SpawnAnimal(species)) => {
            let at = ahead();
            let animal = Animal::new(species, at, at[0].to_bits() as u64);
            critters.spawn(&mut commands, &beasts, animal, None, 0.5);
            (format!("{} erscheint", species.traits().name), true)
        }
        Ok(Command::Give(item, n)) => {
            let left = bag.items.add(item, n);
            (format!("{}x {} in der Tasche", n - left, item.name()), true)
        }
        Ok(Command::Guest(who)) => {
            let place = world.fireside();
            if place.lacks == 0 {
                let [fx, fy, fz] = place.fire;
                if (6.0..18.2).contains(&day.hours) {
                    day.hours = 18.2;
                }
                (evening.forced, evening.again) = (Some(who), true);
                let again = !who.map_or(0, |w| w.bit());
                tale.story.arrived &= again;
                tale.story.met &= again;
                travel.go(0, [fx as f32 + 1.5, fz as f32 + 1.5], Some(fy as f32));
                // Up the river.
                (travel.player.yaw, travel.player.pitch) = (0.0, 0.0);
                ("Es wird Abend ...".into(), true)
            } else {
                (format!("Am Feuer fehlt: {}", bricks_world::beach::lacks(place.lacks)), false)
            }
        }
        Ok(Command::Voice(id)) => {
            voice.say(id);
            (format!("Stimme: {id}"), true)
        }
        Ok(Command::Mining(v)) => {
            mining.factor = v;
            (format!("Abbau-Tempo: {v}x"), true)
        }
        Ok(Command::Time(v)) => {
            day.hours = v % 24.0;
            (format!("Uhrzeit: {v}"), true)
        }
        Ok(Command::TimeSpeed(v)) => {
            day.speed = v;
            (format!("Tempo der Tageszeit: {v}x"), true)
        }
    };
    console.say(message);
    if done {
        console.set_open(false, &mut cursor);
    } else {
        console.input.line = "/".into();
    }
}

fn show(
    mut commands: Commands,
    mut console: ResMut<Console>,
    time: Res<Time<Real>>,
    tale: Res<Tale>,
    panel: Single<(Entity, &mut Visibility), With<Panel>>,
    mut shown: Local<(bool, String, String)>,
) {
    let (panel, mut visible) = panel.into_inner();
    if console.fresh {
        console.fresh = false;
        console.until = time.elapsed_secs() + MESSAGE_SECONDS;
    }
    // A message would cover the log book; it comes when that is closed.
    if tale.open() {
        console.until += time.delta_secs();
    }
    let message = if console.open || !tale.open() && time.elapsed_secs() < console.until {
        &*console.message
    } else {
        ""
    };
    let now = (console.open, console.input.line.clone(), message.to_string());
    if *shown == now {
        return;
    }
    *visible = if now.0 || !now.2.is_empty() { Visibility::Inherited } else { Visibility::Hidden };
    let text = |s: String, color: Color| style::text(s, 15.0, color);
    commands.entity(panel).despawn_children().with_children(|p| {
        if !now.2.is_empty() {
            p.spawn(text(now.2.clone(), TEXT));
        }
        if !now.0 {
            return;
        }
        p.spawn(text(format!("{}_", now.1), ACCENT));
        for (word, about) in options(&now.1) {
            p.spawn((
                Node {
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                    column_gap: Val::Px(12.0),
                    border_radius: BorderRadius::MAX,
                    ..default()
                },
                BackgroundColor(FIELD),
                Clickable,
                Suggestion(word),
            ))
            .with_children(|row| {
                row.spawn(text(word.into(), TEXT));
                row.spawn(text(about.into(), DIM));
            });
        }
    });
    *shown = now;
}
