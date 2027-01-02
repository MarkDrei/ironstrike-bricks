//! Plays the real game without window, graphics and sound: every update is one step of 1/30 s, keys
//! and taps go in as the messages a window would send. Hundreds of times faster than the browser.

use bevy::app::PluginGroupBuilder;
use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::touch::{TouchInput, TouchPhase};
use bevy::log::LogPlugin;
use bevy::prelude::*;
use bevy::render::RenderPlugin;
use bevy::render::settings::WgpuSettings;
use bevy::ui::UiGlobalTransform;
use bevy::window::PrimaryWindow;
use bevy::winit::{WinitPlugin, WinitSettings};

use bricks_world::Block;
use bricks_world::Skill;
use bricks_world::animals::{Doing, Species};
use bricks_world::camp::camp_place;
use bricks_world::combat::Move;
use bricks_world::creatures::Home;
use bricks_world::creatures::Kind as Creatures;
use bricks_world::items::Item;
use bricks_world::parts::Kind;
use bricks_world::residents::{Resident, Who};
use bricks_world::ruins::Site;
use bricks_world::song::SONG;
use bricks_world::story::{Deed, Goal, ferryman_place};

use crate::ferryman::Barge;
use bricks_world::wreck::{DEEP, SHIP};

use crate::arms::{Limb, MOST_BEND};
use crate::beasts::shots::{Flying, Puddle};
use crate::beasts::{Beast, Falling};
use crate::boat::Ship;
use crate::building::Building;
use crate::config::Settings;
use crate::critters::Critter;
use crate::hotbar::Hotbar;
use crate::inventory::Bag;
use crate::mining::Mining;
use crate::needs::Condition;
use crate::player::{Mode, Player};
use crate::quests::Tale;
use crate::residents::{Chat, Neighbour, Residents};
use crate::save::SaveState;
use crate::sky::DayTime;
use crate::touch::Button;
use crate::ui::Clickable;
use crate::voice::Voice;
use crate::world::{Blocks, Terrain, WorldProgress, distance, model_level};

const SIZE: Vec2 = Vec2::new(800.0, 400.0);

struct Game {
    app: App,
    window: Entity,
}

impl Game {
    /// Starts with these parameters (as in the address of the web page) and builds the world.
    fn new(query: &str) -> Self {
        let mut settings = Settings::default();
        for pair in
            format!("test&seed=1234&view=player&gfx=221120&{query}").split('&').filter(|p| !p.is_empty())
        {
            let (key, value) = pair.split_once('=').map_or((pair, None), |(k, v)| (k, Some(v)));
            settings.apply(key, value);
        }
        let window = Window { resolution: (SIZE.x as u32, SIZE.y as u32).into(), ..default() };
        let engine: PluginGroupBuilder = DefaultPlugins
            .set(WindowPlugin { primary_window: Some(window), ..default() })
            .set(RenderPlugin {
                render_creation: WgpuSettings { backends: None, ..default() }.into(),
                ..default()
            })
            .disable::<LogPlugin>()
            .disable::<WinitPlugin>();
        let mut app = crate::game(settings, engine);
        app.init_resource::<WinitSettings>();
        app.finish();
        app.cleanup();
        app.update();
        let window =
            app.world_mut().query_filtered::<Entity, With<PrimaryWindow>>().single(app.world()).unwrap();
        let mut game = Self { app, window };
        for _ in 0..5000 {
            if game.get::<WorldProgress>().ready() {
                return game;
            }
            game.steps(1);
        }
        panic!("the world was never ready");
    }

    fn get<R: Resource>(&self) -> &R {
        self.app.world().resource::<R>()
    }

    fn steps(&mut self, n: usize) {
        for _ in 0..n {
            self.app.update();
        }
    }

    fn send_key(&mut self, key_code: KeyCode, logical_key: Key, text: Option<&str>, state: ButtonState) {
        let (text, window) = (text.map(Into::into), self.window);
        let event = KeyboardInput { key_code, logical_key, state, text, repeat: false, window };
        self.app.world_mut().write_message(event);
    }

    /// Holds a key down for some steps.
    fn hold(&mut self, key: KeyCode, steps: usize) {
        self.send_key(key, Key::F24, None, ButtonState::Pressed);
        self.steps(steps);
        self.send_key(key, Key::F24, None, ButtonState::Released);
        self.steps(1);
    }

    fn tip(&mut self, key: KeyCode) {
        self.hold(key, 1);
    }

    fn command(&mut self, line: &str) {
        for c in format!("/{line}").chars() {
            let c = c.to_string();
            self.send_key(KeyCode::F24, Key::Character(c.as_str().into()), Some(&c), ButtonState::Pressed);
        }
        self.steps(1);
        self.send_key(KeyCode::Enter, Key::Enter, None, ButtonState::Pressed);
        self.steps(2);
    }

    /// Part of a touch, at a place given as parts of the window.
    fn touch(&mut self, phase: TouchPhase, x: f32, y: f32) {
        let (window, position) = (self.window, SIZE * Vec2::new(x, y));
        self.app.world_mut().write_message(TouchInput { phase, position, window, force: None, id: 1 });
        self.steps(1);
    }

    fn tap(&mut self, x: f32, y: f32) {
        self.touch(TouchPhase::Started, x, y);
        self.touch(TouchPhase::Ended, x, y);
    }

    /// A finger taps a button of the controller.
    fn push(&mut self, button: Button) {
        let world = self.app.world_mut();
        let mut all = world.query::<(&Button, &Node, &Visibility)>();
        let (_, node, _) =
            all.iter(world).find(|(b, _, v)| **b == button && **v != Visibility::Hidden).unwrap();
        let (Val::Px(x), Val::Px(y), Val::Px(w)) = (node.left, node.top, node.width) else { panic!() };
        let at = Vec2::new(x + w / 2.0, y + w / 2.0) / SIZE;
        self.tap(at.x, at.y);
    }

    /// Names and places of the visible buttons.
    fn buttons(&mut self) -> Vec<(String, Vec2)> {
        let world = self.app.world_mut();
        let mut all =
            world.query_filtered::<(&Name, &UiGlobalTransform, &InheritedVisibility), With<Clickable>>();
        let seen = all.iter(world).filter(|(.., visible)| visible.get());
        seen.map(|(name, tf, _)| (name.to_string(), tf.translation / SIZE)).collect()
    }

    /// A finger taps the button with this name. A menu that has just opened needs a step.
    fn press(&mut self, name: &str) {
        self.steps(1);
        let all = self.buttons();
        let Some((_, at)) = all.iter().find(|(n, _)| n == name) else {
            panic!("no button {name} in {all:?}")
        };
        self.tap(at.x, at.y);
    }

    fn feet(&self) -> Vec3 {
        self.get::<Player>().body.pos.into()
    }

    /// Where the player is after some steps.
    fn after(&mut self, steps: usize) -> Vec3 {
        self.steps(steps);
        self.feet()
    }

    fn world(&self) -> i32 {
        self.get::<Blocks>().0.generator.world
    }

    fn beasts(&mut self) -> usize {
        let world = self.app.world_mut();
        world.query::<&Beast>().iter(world).count()
    }

    /// How many of an item are in the bag.
    fn count(&self, id: &str) -> u32 {
        let slots = self.get::<Bag>().items.slots.iter().flatten();
        slots.filter(|(item, _)| item.id() == id).map(|&(_, n)| n as u32).sum()
    }
}

#[test]
fn the_ferryman_comes_at_dusk_and_talks() {
    let mut g = Game::new("time=12");
    g.command("set story 6");
    assert!(g.get::<Tale>().quest().is_some_and(|q| q.goal == Goal::House), "the main story is active");
    for button in ["quests", "quest:ferryman", "follow"] {
        g.press(button);
        g.steps(2);
    }
    g.tip(KeyCode::KeyJ);
    let [x, z] = g.get::<Tale>().quest().and_then(|q| q.place).expect("a place to go");
    // In front of the player, who still looks in the direction of the start.
    let there = format!("teleport {} {}", x + 2.8, z + 4.1);
    g.command(&there);
    g.steps(150);
    assert_eq!(g.get::<Tale>().story.talks, 0, "nobody waits by day");
    g.command("set time 20");
    g.steps(130);
    assert_eq!(g.get::<Tale>().story.talks, 1, "{:?}", g.get::<Player>().body.pos);
    assert_eq!(g.get::<Voice>().0, Some(Some("faehrmann_1")));
    // The player has sunk into the water since.
    g.command(&there);
    g.tap(0.5, 0.5);
    g.steps(1);
    assert_eq!(g.get::<Tale>().story.talks, 2);
    assert!(g.get::<DayTime>().hours > 20.0);
    // Below is his mirror image, with words of his own that change nothing in the story.
    g.command("world -1");
    g.command(&there);
    g.steps(130);
    assert_eq!(g.get::<Voice>().0, Some(Some("faehrmann_unten_1")), "he greets");
    for n in [2, 3, 4, 5, 1] {
        g.command(&there);
        g.tap(0.5, 0.5);
        g.steps(1);
        assert_eq!(g.get::<Voice>().0.flatten(), Some(format!("faehrmann_unten_{n}").as_str()));
    }
    assert_eq!((g.world(), g.get::<Tale>().story.talks), (-1, 2));
}

#[test]
fn three_flowers_pay_the_ferryman_and_lead_to_the_camp() {
    let mut g = Game::new("time=20");
    g.command("set story 6");
    g.app.world_mut().resource_mut::<Tale>().story.talks = 6;
    let [x, z] = ferryman_place(&g.get::<Blocks>().0.generator);
    let there = format!("teleport {} {}", x + 2.8, z + 4.1);
    let ask = |g: &mut Game| {
        g.command(&there);
        g.tap(0.5, 0.5);
        g.steps(1);
        g.get::<Voice>().0
    };
    g.command(&there);
    g.steps(130);
    assert_eq!(ask(&mut g), Some(Some("faehrmann_6")), "his price");
    g.command("give emberflower 2");
    assert_eq!(ask(&mut g), Some(Some("faehrmann_6")), "not enough");
    g.command("give emberflower 2");
    assert_eq!((ask(&mut g), g.count("emberflower")), (Some(Some("faehrmann_7")), 1));
    assert!(!g.get::<Tale>().open(), "he may finish speaking");
    g.steps(1200);
    assert!(g.get::<Tale>().open() && g.get::<Voice>().0 == Some(Some("brief_7")));
    g.press("close");
    // The place is known, but only in its own world.
    let [x, _, z] = camp_place(1234);
    g.command(&format!("teleport {x} {z}"));
    g.steps(5);
    assert!(!g.get::<Tale>().open());
    g.command("world 4");
    g.command(&format!("teleport {x} {z}"));
    g.steps(5);
    assert!(g.get::<Tale>().open() && g.get::<Voice>().0 == Some(Some("brief_8")));
    assert_eq!(g.get::<Tale>().story.found, 255);
}

#[test]
fn the_ferryman_drives_away_from_the_player_at_dawn() {
    let mut g = Game::new("time=20");
    g.command("set story 6");
    g.app.world_mut().resource_mut::<Tale>().story.talks = 6;
    let [x, z] = ferryman_place(&g.get::<Blocks>().0.generator);
    let barge = |g: &mut Game| {
        let mut all = g.app.world_mut().query_filtered::<(&Transform, &Visibility), With<Barge>>();
        let seen = all.iter(g.app.world()).find(|b| *b.1 != Visibility::Hidden);
        seen.map(|b| Vec2::new(b.0.translation.x, b.0.translation.z))
    };
    let [fx, fz] = g.get::<Blocks>().0.generator.current(x as i32, z as i32);
    // The player waits upstream, then downstream.
    for side in [-6.0, 6.0] {
        let there = Vec2::new(x, z) + Vec2::new(fx, fz).normalize() * side;
        g.command("set time 20");
        g.steps(130);
        assert!(barge(&mut g).is_some_and(|b| b.distance(Vec2::new(x, z)) < 0.1));
        g.command(&format!("teleport {} {}", there.x, there.y));
        g.command("set time 12");
        let (mut far, mut frames) = (5.0, 0);
        while let Some(at) = barge(&mut g) {
            assert!(at.distance(there) > far - 0.01, "comes closer: {at} {there} {far}");
            far = at.distance(there);
            assert!(g.get::<Blocks>().0.generator.shore(at.x as i32, at.y as i32) < -1.0, "on land");
            g.steps(1);
            frames += 1;
            assert!(frames < 400, "never gone");
        }
        assert!(far > 20.0, "{far}");
    }
}

/// Hundreds of round bushes with all their corners would be half of everything that is drawn.
#[test]
fn far_bushes_have_fewer_corners() {
    let mut g = Game::new("gfx=221100");
    for x in [0.0, 70.0] {
        let [x, z] = [g.feet().x + x, g.feet().z];
        g.command(&format!("teleport {x} {z}"));
        g.steps(400);
        let levels = &g.get::<Terrain>().levels;
        for (&pos, &level) in levels {
            let d = distance(pos, g.feet());
            assert!(level >= model_level(d - 4.0) && level <= model_level(d), "{pos:?} {d} m: {level}");
        }
        assert!(levels.values().any(|&l| l == 0) && levels.values().any(|&l| l == 2), "{levels:?}");
    }
}

#[test]
fn walks_jumps_and_flies() {
    let mut g = Game::new("");
    g.steps(5);
    let start = g.feet();
    assert!(start.y.fract().abs() < 0.01 && g.get::<Player>().mode == Mode::Walk);
    g.hold(KeyCode::Space, 1);
    let heights: Vec<f32> = (0..14).map(|_| g.after(1).y - start.y).collect();
    let top = heights.iter().fold(0.0f32, |a, &b| a.max(b));
    assert!((1.45..1.51).contains(&top), "jumps {top} m");
    assert!((g.after(12).y - start.y).abs() < 0.01, "lands again");
    g.hold(KeyCode::KeyW, 10);
    assert!(g.feet().distance(start) > 0.5);
    g.tip(KeyCode::KeyF);
    assert_eq!(g.get::<Player>().mode, Mode::Walk, "only the command");
    g.command("fly");
    assert_eq!(g.get::<Player>().mode, Mode::Fly);
    g.command("fly");
    assert_eq!(g.get::<Player>().mode, Mode::Walk);
}

#[test]
fn holding_a_finger_mines_and_dragging_looks() {
    let mut g = Game::new("");
    g.touch(TouchPhase::Started, 0.5, 0.8);
    g.steps(8);
    assert_eq!(g.get::<Mining>().broken, 0, "too short");
    g.steps(30);
    g.touch(TouchPhase::Ended, 0.5, 0.8);
    let broken = g.get::<Mining>().broken;
    assert!(broken >= 1 && g.get::<Bag>().items.slots[0].is_some());
    let yaw = g.get::<Player>().yaw;
    g.touch(TouchPhase::Started, 0.5, 0.6);
    g.touch(TouchPhase::Moved, 0.6, 0.6);
    g.steps(40);
    g.touch(TouchPhase::Ended, 0.6, 0.6);
    assert!(g.get::<Mining>().broken == broken && g.get::<Player>().yaw != yaw);
}

#[test]
fn slots_are_chosen_by_key_and_tap() {
    let mut g = Game::new("");
    g.command("give boat 5"); // one per slot
    g.command("give stone 2");
    g.tip(KeyCode::Digit3);
    assert_eq!(g.get::<Hotbar>().selected, 2);
    // Slots are 5 % of the width plus 2 px wide; this is the sixth.
    g.tap(0.5 + 0.05 + 2.0 / SIZE.x, 1.0 - (6.0 + SIZE.x * 0.025) / SIZE.y);
    assert_eq!((g.get::<Hotbar>().selected, g.get::<Mining>().placed), (5, 0));
    g.tap(0.5, 0.8);
    assert_eq!((g.get::<Mining>().placed, g.count("stone")), (1, 1));
}

#[test]
fn crafts_in_the_bag_and_at_the_workbench() {
    let mut g = Game::new("");
    let make = |g: &mut Game, item: &str| {
        g.press(&format!("recipe:{item}"));
        g.press("craft");
    };
    g.command("set story 6");
    g.command("give wood 6");
    g.tip(KeyCode::KeyE);
    assert!(g.get::<Bag>().open);
    (0..5).for_each(|_| make(&mut g, "planks"));
    assert_eq!((g.count("planks"), g.count("wood")), (20, 1));
    make(&mut g, "stick");
    make(&mut g, "workbench");
    assert_eq!((g.count("workbench"), g.count("stick"), g.count("wood")), (1, 4, 0));
    make(&mut g, "wood_shovel");
    assert_eq!(g.count("wood_shovel"), 0, "needs the workbench");
    let slot = g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|(i, _)| i.id() == "workbench"));
    g.press(&format!("slot{}", slot.unwrap()));
    g.press("slot0");
    assert_eq!(g.get::<Bag>().items.slots[0].map(|(i, _)| i.id()), Some("workbench"), "moved");
    g.tip(KeyCode::KeyE);
    g.tip(KeyCode::Digit1);
    g.tap(0.5, 0.7);
    assert_eq!((g.get::<Mining>().placed, g.count("workbench"), g.get::<Bag>().open), (1, 0, false));
    g.tap(0.5, 0.65);
    assert!(g.get::<Bag>().open, "a tap on the workbench opens it");
    make(&mut g, "wood_shovel");
    assert_eq!(g.count("wood_shovel"), 1);
}

#[test]
fn ore_is_forged_at_the_workbench() {
    let mut g = Game::new("");
    for thing in ["workbench 1", "coal 1", "stick 2"] {
        g.command(&format!("give {thing}"));
    }
    g.tip(KeyCode::Digit1);
    g.tap(0.5, 0.7);
    assert_eq!(g.count("workbench"), 0, "placed");
    g.command("give iron_ore 3");
    g.tip(KeyCode::KeyE);
    g.press("recipe:iron_pickaxe");
    g.press("craft");
    assert_eq!(["iron_pickaxe", "iron_ore", "coal", "stick"].map(|i| g.count(i)), [1, 0, 0, 0]);
}

#[test]
fn eats_plants_and_sleeps() {
    let mut g = Game::new("");
    let (bush, bed) = ([0.52, 0.75], [0.66, 0.66]);
    let tap = |g: &mut Game, [x, y]: [f32; 2]| g.tap(x, y);
    g.command("set food 50");
    g.command("give berries 2");
    tap(&mut g, bed);
    assert!(g.get::<Condition>().needs.food > 54.0 && g.count("berries") == 1);
    tap(&mut g, bed);
    g.command("give berry_bush 1");
    tap(&mut g, bush);
    assert_eq!((g.get::<Mining>().placed, g.count("berry_bush")), (1, 0));
    tap(&mut g, bush);
    assert_eq!(g.count("berries"), 0, "a new bush has none yet");
    g.command("give bed 1");
    tap(&mut g, bed);
    assert_eq!((g.get::<Mining>().placed, g.count("bed")), (2, 0));
    g.command("set time 12");
    tap(&mut g, bed);
    assert!((11.0..13.0).contains(&g.get::<DayTime>().hours), "nobody sleeps at noon");
    g.command("set time 22");
    g.command("set unease 50");
    assert!(g.get::<Condition>().needs.unease > 40.0);
    tap(&mut g, bed);
    assert!((6.0..7.0).contains(&g.get::<DayTime>().hours) && g.get::<Condition>().needs.unease == 0.0);
    tap(&mut g, bush);
    let berries = g.count("berries");
    assert!(berries >= 2, "bears in the morning");
    g.command("teleport 400 -300");
    assert!(g.feet().xz().distance(Vec2::new(400.0, -300.0)) < 1.0);
    g.command("world -1");
    g.command("respawn");
    assert!(g.world() == 0 && g.feet().x < 390.0 && g.count("berries") == berries);
}

#[test]
fn grows_food_and_feels_hunger() {
    let mut g = Game::new("");
    let spot = [0.52, 0.75];
    g.command("give grain 1");
    g.tap(spot[0], spot[1]);
    assert_eq!((g.get::<Mining>().placed, g.count("grain")), (0, 1), "not on grass");
    g.command("give rake 1");
    g.tip(KeyCode::Digit2);
    g.tap(spot[0], spot[1]);
    g.tip(KeyCode::Digit1);
    g.tap(spot[0], spot[1]);
    assert_eq!((g.get::<Mining>().placed, g.count("grain")), (1, 0), "sown");
    g.tap(spot[0], spot[1]);
    assert_eq!(g.count("grain"), 0, "has just come up");
    let night = |g: &mut Game| {
        for hour in [22, 7] {
            g.command(&format!("set time {hour}"));
            g.steps(2);
        }
    };
    night(&mut g);
    night(&mut g);
    g.tap(spot[0], spot[1]);
    let grain = g.count("grain");
    assert!((2..=4).contains(&grain), "{grain}");
    // Hungry: a symbol with words, a tap hides them, and food takes it away.
    let shown = |g: &mut Game| {
        let mut all = g.app.world_mut().query::<(&Name, &Node)>();
        let on = all
            .iter(g.app.world())
            .filter(|(n, node)| n.starts_with("effect:") && node.display != Display::None);
        on.map(|(n, _)| n.to_string()).collect::<Vec<_>>()
    };
    assert!(shown(&mut g).is_empty());
    g.command("set food 20");
    g.steps(2);
    assert_eq!(shown(&mut g), ["effect:Hungry"]);
    assert!(g.get::<Tale>().story.hungry);
    g.command("set food 5");
    g.steps(2);
    assert_eq!(shown(&mut g), ["effect:Starving"]);
    g.command("give bread 1");
    g.tip(KeyCode::Digit3);
    g.tap(0.66, 0.66);
    g.steps(2);
    assert!(g.count("bread") == 0 && shown(&mut g).is_empty());
    // Below home nothing grows without a sky tree.
    g.command("world -1");
    g.command("give carrot_seeds 1");
    g.tip(KeyCode::Digit3);
    let before = g.get::<Mining>().placed;
    g.tap(spot[0], spot[1]);
    assert_eq!((g.get::<Mining>().placed, g.count("carrot_seeds")), (before, 1));
}

#[test]
fn fights_and_wakes_from_a_bad_dream() {
    let mut g = Game::new("");
    g.steps(60);
    assert_eq!(g.beasts(), 0, "none at home");
    g.command("give stone_sword 1");
    g.command("spawn golem");
    assert_eq!(g.beasts(), 1);
    // A finger stays on it; it comes closer by itself.
    g.touch(TouchPhase::Started, 0.51, 0.55);
    for _ in 0..400 {
        if g.beasts() > 0 {
            g.steps(1);
        }
    }
    g.touch(TouchPhase::Ended, 0.51, 0.55);
    // It breaks down and is gone after a while.
    let falling = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Falling>().iter(world).count()
    };
    assert_eq!(falling(&mut g), 1);
    g.steps(150);
    assert_eq!(falling(&mut g), 0);
    assert_eq!((g.beasts(), g.count("granite"), g.get::<Mining>().broken), (0, 3, 0));
    g.command("world -1");
    assert_eq!(g.world(), -1);
    (0..4).for_each(|_| g.command("spawn golem"));
    let mut hurt = false;
    for _ in 0..600 {
        if g.world() == -1 {
            g.steps(1);
            hurt |= g.get::<Condition>().needs.life < 100.0;
        }
    }
    assert!(hurt && g.world() == 0 && g.count("stone_sword") == 1);
    assert_eq!(g.get::<Condition>().needs.life, 100.0);
    assert_eq!(g.get::<Voice>().0, Some(Some("traum")));
}

#[test]
fn toads_spit_mud_that_holds_back() {
    let mut g = Game::new("time=12");
    let count = |g: &mut Game| {
        let world = g.app.world_mut();
        [world.query::<&Flying>().iter(world).count(), world.query::<&Puddle>().iter(world).count()]
    };
    g.command("spawn toad");
    let mut seen = [0; 2];
    let mut slowest = 1.0f32;
    for _ in 0..400 {
        g.steps(1);
        let now = count(&mut g);
        seen = [seen[0].max(now[0]), seen[1].max(now[1])];
        slowest = slowest.min(g.get::<Condition>().mired);
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
    let condition = g.get::<Condition>();
    assert!(
        condition.needs.life < 100.0 && slowest < 0.5,
        "hit, and stands in the mud: {slowest}, {}",
        condition.needs.life
    );
}

#[test]
fn running_takes_breath_and_makes_better() {
    let mut g = Game::new("time=12");
    g.command("teleport 60 60");
    g.steps(60);
    let level = |g: &Game| g.get::<Bag>().skills.0[Skill::Sprinting as usize];
    let breath = |g: &Game| g.get::<Condition>().stamina;
    g.hold(KeyCode::KeyW, 30);
    assert_eq!((breath(&g).left, level(&g)), (100.0, 0.0), "walking is free");
    g.send_key(KeyCode::ShiftLeft, Key::Shift, None, ButtonState::Pressed);
    g.hold(KeyCode::KeyW, 60);
    assert!(breath(&g).left < 80.0 && level(&g) > 0.0);
    g.hold(KeyCode::KeyW, 250);
    assert!(breath(&g).left < 31.0, "ran until out of breath");
    assert!(g.get::<Player>().swimming && g.feet().y > -2.0, "ran into the river and swims on");
    g.send_key(KeyCode::ShiftLeft, Key::Shift, None, ButtonState::Released);
    g.steps(240);
    assert_eq!(breath(&g).left, 100.0);
    // On the phone the stick is pulled far out of its ring.
    g.touch(TouchPhase::Started, 0.2, 0.7);
    g.touch(TouchPhase::Moved, 0.2, 0.3);
    g.steps(30);
    assert!(breath(&g).left < 95.0);
    g.touch(TouchPhase::Ended, 0.2, 0.3);
    // Blows cost breath, too.
    g.steps(240);
    g.command("spawn golem");
    g.touch(TouchPhase::Started, 0.51, 0.55);
    g.steps(75);
    assert!(breath(&g).left < 95.0);
}

/// Life lost at the first slam of a golem; the guard goes up so many seconds (of the move) before it lands.
fn slam_at(things: &[&str], early: Option<f32>) -> (Game, f32) {
    let mut g = Game::new("time=12&world=-2");
    things.iter().for_each(|t| g.command(&format!("give {t} 1")));
    g.command("spawn golem");
    let mut up = false;
    for _ in 0..300 {
        g.steps(1);
        let world = g.app.world_mut();
        let attack = world.query::<&Beast>().iter(world).find_map(|b| b.0.attack);
        let lands = Move::Slam.script().lands[0];
        let since = attack.filter(|(m, _)| *m == Move::Slam).map(|(_, t)| t);
        if since.is_some_and(|t| t > lands + 0.05) || up && since.is_none() {
            let lost = 100.0 - g.get::<Condition>().needs.life;
            return (g, lost);
        }
        if !up && since.zip(early).is_some_and(|(t, early)| t > lands - early) {
            // The button with the shield.
            g.touch(TouchPhase::Started, 0.9225, 0.555);
            up = true;
        }
    }
    panic!("no slam");
}

#[test]
fn parrying_helps_and_throws_back_in_the_right_moment() {
    let stunned = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Beast>().iter(world).any(|b| b.0.stunned > 0.0)
    };
    let (mut g, all) = slam_at(&["iron_sword"], None);
    assert!(all > 20.0 && !stunned(&mut g));
    let (mut g, part) = slam_at(&["iron_sword"], Some(0.8));
    assert!(part > 5.0 && part < 0.6 * all && !stunned(&mut g), "{part} of {all}");
    assert!(g.get::<Condition>().stamina.left < 90.0);
    let (_, less) = slam_at(&["iron_sword", "iron_shield"], Some(0.8));
    assert!(less > 0.0 && less < part, "{less} with a shield");
    let (mut g, none) = slam_at(&["wood_sword"], Some(0.2));
    assert!(none == 0.0 && stunned(&mut g), "{none}");
}

#[test]
fn gloved_hands_hold_tool_and_shield() {
    // Which hands are seen; they must sit at the handle, and no wrist may be bent much.
    fn hands(g: &mut Game) -> Vec<f32> {
        let world = g.app.world_mut();
        let held = world.query_filtered::<&Transform, With<crate::hand::Hand>>().single(world).unwrap();
        let held = held.translation;
        let mut limbs = world.query::<(&Limb, &Visibility)>();
        let seen = limbs.iter(world).filter(|(_, v)| **v != Visibility::Hidden);
        let mut sides = vec![];
        for (limb, _) in seen {
            let [palm, arm] = limb.joints.map(|j| *world.get::<Transform>(j).unwrap());
            assert!(palm.rotation.angle_between(arm.rotation) < MOST_BEND + 0.01);
            assert!(limb.side < 0.0 || palm.translation == held);
            sides.push(limb.side);
        }
        sides.sort_by(f32::total_cmp);
        sides
    }
    let mut g = Game::new("time=12");
    assert!(hands(&mut g).is_empty());
    g.command("give wood_pickaxe 1");
    assert_eq!(hands(&mut g), [1.0]);
    let mut g = Game::new("time=12");
    g.command("give iron_sword 1");
    g.command("give iron_shield 1");
    assert_eq!(hands(&mut g), [-1.0, 1.0]);
    g.touch(TouchPhase::Started, 0.51, 0.55);
    for _ in 0..90 {
        g.steps(1);
        hands(&mut g);
    }
}

#[test]
fn a_quick_step_aside_near_creatures() {
    let mut g = Game::new("time=12");
    g.command("teleport 60 60");
    g.steps(60);
    let twice = |g: &mut Game| {
        let before = g.feet();
        g.hold(KeyCode::KeyD, 2);
        g.hold(KeyCode::KeyD, 2);
        g.steps(12);
        g.feet().distance(before)
    };
    assert!(twice(&mut g) < 1.2, "nobody is near");
    g.command("spawn toad");
    let far = twice(&mut g);
    assert!((2.0..4.0).contains(&far), "{far} m");
    assert!(g.get::<Condition>().stamina.left < 95.0);
}

#[test]
fn shades_come_out_of_the_mist_and_strike() {
    let mut g = Game::new("time=12");
    // Away from the campfire, which it shuns.
    g.command("teleport 60 60");
    g.steps(60);
    g.command("spawn shade");
    g.steps(75);
    assert!(g.get::<Condition>().needs.life < 100.0);
}

#[test]
fn creatures_keep_their_distance_at_first() {
    let mut g = Game::new("world=-1&time=10&gfx=221120");
    g.steps(150);
    assert_eq!(g.beasts(), 0, "none by day in the first world below");
    g.command("set time 21");
    let me = g.feet();
    let mut nearest = f32::MAX;
    for _ in 0..600 {
        g.steps(1);
        let world = g.app.world_mut();
        for Beast(c, _) in world.query::<&Beast>().iter(world) {
            nearest = nearest.min(me.distance(c.body.pos.into()));
        }
    }
    assert!(g.beasts() >= 2, "{} around", g.beasts());
    assert!((15.0..70.0).contains(&nearest), "{nearest} m away");
    assert_eq!(g.get::<Condition>().needs.life, 100.0);
    g.command("set time 10");
    g.steps(60);
    assert_eq!(g.beasts(), 0, "gone in the morning");
}

#[test]
fn animals_live_in_the_world_and_run_from_runners() {
    fn all(g: &mut Game) -> Vec<(Species, Doing, Vec3)> {
        let world = g.app.world_mut();
        let mut found = world.query::<&Critter>();
        found.iter(world).map(|Critter(a, _)| (a.species, a.doing, a.body.pos.into())).collect()
    }
    let mut g = Game::new("cam=300,20,246,0,0&time=10");
    g.command("fly");
    g.command("teleport 300 246");
    g.steps(120);
    let (me, there) = (g.feet(), all(&mut g));
    assert!((4..=14).contains(&there.len()), "{there:?}");
    assert!(there.iter().all(|(.., at)| at.distance(me) > 12.0), "{there:?}");
    // One next to the player: stays while the player stands, runs from a runner.
    g.command("spawn hare");
    let near = |g: &mut Game| {
        let me = g.feet();
        all(g)
            .into_iter()
            .filter(|&(s, _, at)| s == Species::Hare && at.distance(me) < 9.0)
            .collect::<Vec<_>>()
    };
    g.steps(20);
    assert!(near(&mut g).iter().any(|(_, doing, _)| *doing != Doing::Flee));
    g.hold(KeyCode::KeyW, 5);
    assert!(near(&mut g).iter().any(|(_, doing, _)| *doing == Doing::Flee), "{:?}", near(&mut g));
    // Nobody follows into another world.
    g.command("bauten");
    g.steps(5);
    assert!(all(&mut g).is_empty());
}

#[test]
fn a_fed_animal_becomes_a_friend() {
    let mut g = Game::new("cam=300,20,246,0,0&time=10");
    g.command("fly");
    g.command("teleport 300 246");
    g.steps(30);
    g.command("give berries 2");
    g.command("spawn doe");
    g.steps(90);
    let doe = |g: &mut Game| {
        let (me, world) = (g.feet(), g.app.world_mut());
        let mut all = world.query::<&Critter>();
        let near = all.iter(world).map(|c| (me.distance(c.0.body.pos.into()), c.0.clone()));
        near.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap()
    };
    let (far, animal) = doe(&mut g);
    assert!(far < 3.0 && !animal.tame && animal.species == Species::Doe, "{far} m away");
    // It stands right in front of the player.
    g.tap(0.5, 0.6);
    g.steps(1);
    assert!(doe(&mut g).1.tame && g.count("berries") == 1);
    g.steps(90);
    g.hold(KeyCode::KeyS, 60);
    g.steps(60);
    let (far, animal) = doe(&mut g);
    assert!(far < 5.0 && animal.tame, "comes along: {far} m away");
}

#[test]
fn swims_rows_and_changes_worlds() {
    // The middle of a river, the same in all parallel worlds.
    let mut g = Game::new("cam=251,3,228,0,0");
    g.command("fly");
    let y = g.after(45).y;
    assert!((-1.9..-0.9).contains(&y), "floats at {y}");
    g.hold(KeyCode::ControlLeft, 20);
    assert!(g.feet().y < -2.5, "dives");
    g.steps(45);
    // Typed letters must not trigger game keys.
    g.command("spawn boat");
    assert!(g.get::<Player>().mode == Mode::Walk && g.get::<Ship>().boat.is_some());
    g.tip(KeyCode::KeyB);
    let start = g.feet();
    assert!(g.get::<Player>().mode == Mode::Boat && start.y > 0.0);
    g.hold(KeyCode::KeyW, 45);
    let there = g.feet();
    assert!(there.distance(start) > 2.0, "rows {}", there.distance(start));
    // Without a light the river does not let anybody through.
    g.tip(KeyCode::KeyX);
    assert_eq!((g.world(), g.get::<Ship>().lost), (0, 1));
    g.app.world_mut().resource_mut::<Tale>().story.talks = 4;
    g.tip(KeyCode::KeyZ);
    assert_eq!((g.world(), g.get::<Ship>().lost), (0, 2), "not down there yet");
    let there = g.feet();
    g.tip(KeyCode::KeyX);
    assert!(g.world() == 1 && g.get::<Player>().mode == Mode::Boat && g.feet().distance(there) < 1.0);
    g.tip(KeyCode::KeyZ);
    assert_eq!(g.world(), 0);
    // Left behind far away and on land: it comes to whoever swims, but not to divers or walkers.
    g.command("fly");
    g.app.world_mut().resource_mut::<Ship>().boat.as_mut().unwrap().pos = [251.0, -400.0];
    g.tip(KeyCode::KeyB);
    assert_eq!(g.get::<Player>().mode, Mode::Fly);
    g.command("fly");
    g.steps(45);
    g.hold(KeyCode::ControlLeft, 40);
    g.tip(KeyCode::KeyB);
    assert_eq!(g.get::<Player>().mode, Mode::Walk, "dives at {}", g.feet().y);
    g.steps(90);
    g.tip(KeyCode::KeyB);
    let boat = g.get::<Ship>().boat.unwrap().pos;
    assert!(g.get::<Player>().mode == Mode::Boat && (boat[1] - 228.0).abs() < 40.0, "{boat:?}");
    g.tip(KeyCode::KeyB);
    assert_eq!(g.get::<Player>().mode, Mode::Walk);
}

#[test]
fn every_world_keeps_its_bag_and_the_chest_travels() {
    let mut g = Game::new("cam=251,3,228,0,0");
    g.command("fly");
    g.steps(45);
    g.command("spawn boat");
    g.command("set story 6");
    g.app.world_mut().resource_mut::<Tale>().story.talks = 4;
    g.command("give planks 30");
    g.command("give stone 5");
    let place = |g: &mut Game, name: &str| {
        let all = g.buttons();
        all.iter().find(|(n, _)| n == name).map(|b| b.1)
    };
    g.tip(KeyCode::KeyE);
    g.steps(1);
    assert!(place(&mut g, "slot0").is_some() && place(&mut g, "slot36").is_none(), "only in the boat");
    g.tip(KeyCode::KeyE);
    g.tip(KeyCode::KeyB);
    g.tip(KeyCode::KeyE);
    g.steps(1);
    // A finger pulls from one slot to the other.
    let pull = |g: &mut Game, from: &str, to: &str| {
        g.steps(1);
        let [a, b] = [from, to].map(|n| place(g, n).unwrap_or_else(|| panic!("no {n}")));
        g.touch(TouchPhase::Started, a.x, a.y);
        g.touch(TouchPhase::Moved, (a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        g.touch(TouchPhase::Moved, b.x, b.y);
        g.touch(TouchPhase::Ended, b.x, b.y);
    };
    let chest = |g: &Game| g.get::<Bag>().chest.map(|s| s.map(|(i, n)| (i.id(), n)));
    pull(&mut g, "slot0", "slot36");
    assert_eq!((chest(&g), g.count("planks")), ([Some(("planks", 20)), None, None], 10));
    pull(&mut g, "slot1", "slot37");
    assert_eq!((chest(&g)[1], g.count("stone")), (None, 5), "stone stays");
    // Let go beside the slots nothing happens; in the bag and its bar pulling works, too.
    pull(&mut g, "slot1", "craft");
    pull(&mut g, "slot1", "slot12");
    assert_eq!(g.get::<Bag>().items.slots[12].map(|(i, n)| (i.id(), n)), Some(("stone", 5)));
    // Tapping both places still works.
    g.press("slot0");
    g.press("slot3");
    assert_eq!(g.get::<Bag>().items.slots[3].map(|(i, n)| (i.id(), n)), Some(("planks", 10)));
    g.tip(KeyCode::KeyE);

    g.tip(KeyCode::KeyX);
    g.steps(1);
    assert_eq!(
        (g.world(), g.count("planks"), g.count("stone"), chest(&g)[0]),
        (1, 0, 0, Some(("planks", 20)))
    );
    assert!(g.get::<Tale>().story.emptied);
    g.command("give berries 3");
    g.tip(KeyCode::KeyE);
    pull(&mut g, "slot36", "slot5");
    assert_eq!((chest(&g)[0], g.count("planks")), (None, 20));
    g.tip(KeyCode::KeyE);
    // However the player gets home.
    g.command("respawn");
    g.steps(1);
    assert_eq!((g.world(), g.count("planks"), g.count("stone"), g.count("berries")), (0, 10, 5, 0));
    assert!(g.get::<Tale>().story.refilled);
    g.command("world 1");
    assert_eq!((g.count("planks"), g.count("berries"), g.count("stone")), (20, 3, 0));
}

#[test]
fn the_narrator_speaks_first_then_the_first_quest_comes() {
    let mut g = Game::new("");
    // Only the way to the start is there.
    let no_quest = |g: &Game| g.get::<Tale>().quests.iter().all(|q| q.goal == Goal::Start);
    g.steps(25 * 30);
    assert!(g.get::<Voice>().0.is_none() && no_quest(&g), "time to look around");
    g.steps(6 * 30);
    assert_eq!(g.get::<Voice>().0, Some(Some("erzaehler_ankunft")));
    assert!(no_quest(&g), "he may finish");
    g.steps(25 * 30);
    assert_eq!((g.get::<Tale>().story.told, g.get::<Tale>().story.active), (1, Some(Goal::Bottle)));
    // The next words come with the next event, also when nothing is left of the house.
    g.command("set story 4");
    let house = bricks_world::story::house(&g.get::<Blocks>().0.generator);
    for (c, _) in house.iter().filter(|(c, _)| c[1] >= 0) {
        g.app.world_mut().resource_mut::<Blocks>().0.set(c[0], c[1], c[2], Block::Air);
    }
    let [x, z] = g.get::<Tale>().quests.iter().find(|q| q.goal == Goal::House).unwrap().place.unwrap();
    g.command(&format!("teleport {x} {z}"));
    g.steps(15 * 30);
    assert!(g.get::<Tale>().story.visited);
    assert_eq!(g.get::<Voice>().0, Some(Some("erzaehler_fiete")));
}

#[test]
fn a_boat_left_far_away_can_be_replaced() {
    let mut g = Game::new("cam=251,3,228,0,0");
    g.command("fly");
    g.command("give boat 2");
    g.tap(0.5, 0.6);
    g.steps(2);
    assert_eq!(g.count("boat"), 1);
    // Boats do not stack: the other one is in the next slot.
    g.tip(KeyCode::Digit2);
    g.tap(0.5, 0.6);
    g.steps(2);
    assert_eq!(g.count("boat"), 1, "it is right here");
    g.app.world_mut().resource_mut::<Ship>().boat.as_mut().unwrap().pos[0] += 60.0;
    g.tap(0.5, 0.6);
    g.steps(2);
    assert_eq!(g.count("boat"), 0);
}

#[test]
fn letters_are_found_read_and_teach() {
    let mut g = Game::new("");
    g.command("set story 0");
    let known = |g: &mut Game| {
        g.tip(KeyCode::KeyE);
        g.steps(1);
        let n = g.buttons().iter().filter(|(name, _)| name.starts_with("recipe:")).count();
        g.tip(KeyCode::KeyE);
        n
    };
    assert_eq!(known(&mut g), 4, "only planks, sticks, benches and campfires");
    let world = &g.get::<Blocks>().0;
    let benches = bricks_world::beach::camp(&world.generator);
    assert!(benches.iter().all(|([x, y, z], b)| world.block(*x, *y, *z) == Some(*b)), "a new game has them");
    let [x, z] = g.get::<Tale>().quest().and_then(|q| q.place).expect("the bottle at the bank");
    g.command(&format!("teleport {x} {z}"));
    g.steps(30);
    assert!(!g.get::<Tale>().open() && g.get::<Tale>().fished.is_some(), "the bottle is opened first");
    g.steps(90);
    assert!(g.get::<Tale>().open() && g.get::<Tale>().story.found == 1);
    assert_eq!(g.get::<Voice>().0, Some(Some("brief_1")));
    g.press("close");
    g.steps(1);
    assert!(!g.get::<Tale>().open() && g.get::<Voice>().0 == Some(None), "silent when closed");
    assert_eq!(known(&mut g), 5, "and the workbench");
    g.command("respawn");
    g.command("give workbench 1");
    g.steps(5);
    g.tap(0.5, 0.7);
    g.steps(3);
    assert_eq!(g.get::<Mining>().placed, 1);
    assert!(g.get::<Tale>().story.bottle() == Some(1), "the task is done, the next bottle waits");
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Bottle), "and is active at once");
    g.press("quests");
    g.steps(2);
    let names: Vec<_> = g.buttons().into_iter().map(|(n, _)| n).filter(|n| n.starts_with("quest:")).collect();
    assert_eq!(names.len(), 3, "the way to the start, the bottle, one done: {names:?}");
    g.press("follow");
    g.steps(2);
    assert_eq!(g.get::<Tale>().story.active, None, "stays so until something new comes");
    g.press("follow");
    g.steps(2);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Bottle));
    g.press("quest:brief_1");
    g.steps(2);
    g.press("letter");
    g.steps(2);
    assert_eq!(g.get::<Voice>().0, Some(Some("brief_1")), "read again");
    // Back to the book, then to the game.
    g.press("close");
    g.steps(2);
    assert!(g.get::<Tale>().open() && g.get::<Voice>().0 == Some(None));
    // The way to the start, then on with the quest.
    g.tip(KeyCode::Escape);
    assert!(!g.get::<Tale>().open());
    let [x, z] = g.get::<Blocks>().0.generator.start();
    g.command(&format!("teleport {} {z}", x + 30));
    g.press("quests");
    g.steps(2);
    g.press("quest:start");
    g.steps(2);
    g.press("follow");
    g.steps(2);
    g.tip(KeyCode::Escape);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Start));
    g.command(&format!("teleport {x} {z}"));
    g.steps(3);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Bottle));
}

/// The game with a hammer in the hand, boards, and level ground.
fn building_site(query: &str) -> Game {
    let mut g = Game::new(&format!("seed=731&{query}"));
    let [x, _, z] = g.feet().to_array().map(|v| v.floor() as i32);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    let y = blocks.0.generator.height(x, z) + 1;
    for (dx, dz) in (-9..9).flat_map(|x| (-9..9).map(move |z| (x, z))) {
        for h in -3..12 {
            blocks.0.set(x + dx, y + h, z + dz, if h < 0 { Block::Dirt } else { Block::Air });
        }
    }
    let mut player = g.app.world_mut().resource_mut::<Player>();
    player.body.pos = [x as f32 + 0.5, y as f32, z as f32 + 6.5];
    (player.yaw, player.pitch) = (0.0, -0.25);
    g.command("give hammer 1");
    g.command("give planks 99");
    g.steps(2);
    g
}

#[test]
fn grass_spreads_over_bare_earth() {
    let mut g = building_site("");
    let green = |g: &Game| {
        let edits = &g.get::<Blocks>().0.edits[&0];
        edits.values().flat_map(|c| c.values()).filter(|b| b.is_grass()).count()
    };
    let wait = |g: &mut Game| {
        for _ in 0..400 {
            g.app.world_mut().resource_mut::<crate::testhook::SimClock>().seconds += 0.1;
            g.steps(1);
        }
    };
    g.command("set time 22");
    wait(&mut g);
    assert_eq!(green(&g), 0, "not at night");
    g.command("set time 10");
    wait(&mut g);
    assert!((10..200).contains(&green(&g)), "from the edges inwards: {}", green(&g));
}

fn kinds(g: &Game, kind: Kind) -> usize {
    g.get::<Blocks>().0.parts().0.values().filter(|p| p.kind == kind).count()
}

#[test]
fn builds_with_the_hammer_and_opens_the_door() {
    let mut g = building_site("");
    // A finger puts up a plan, which stands while the player looks around and chooses another part.
    g.tap(0.5, 0.6);
    g.steps(1);
    g.press("part1");
    g.touch(TouchPhase::Started, 0.6, 0.3);
    g.touch(TouchPhase::Moved, 0.7, 0.3);
    g.touch(TouchPhase::Ended, 0.7, 0.3);
    assert!(g.get::<Blocks>().0.parts().0.is_empty() && g.count("planks") == 99, "only a plan");
    g.push(Button::Discard);
    g.steps(1);
    assert!(!g.get::<Building>().waits());
    g.press("part0");
    g.app.world_mut().resource_mut::<Player>().yaw = 0.0;
    g.steps(1);
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    assert_eq!((kinds(&g, Kind::Floor), g.count("planks")), (1, 95), "the button lays a floor");
    g.steps(1);
    assert!(!g.get::<Building>().waits(), "once");
    // A held finger pulls up a whole house without turning the view.
    g.press("part9");
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    assert_eq!((kinds(&g, Kind::Floor), g.count("planks")), (0, 99), "and it comes back");
    g.press("part8");
    let yaw = g.get::<Player>().yaw;
    g.touch(TouchPhase::Started, 0.46, 0.62);
    g.steps(12);
    g.touch(TouchPhase::Moved, 0.6, 0.55);
    g.touch(TouchPhase::Ended, 0.6, 0.55);
    g.steps(1);
    assert_eq!(kinds(&g, Kind::Door), 0);
    g.push(Button::Build);
    g.steps(1);
    let rest = g.count("planks");
    assert!(kinds(&g, Kind::Floor) >= 4 && kinds(&g, Kind::Door) == 1 && rest < 45, "{rest} left");
    assert_eq!(g.get::<Player>().yaw, yaw);
    assert_eq!(g.get::<Mining>().broken, 0);
    // To the door, open it with the empty hand and go in.
    let door = |g: &Game| {
        let all = &g.get::<Blocks>().0.parts().0;
        all.iter().find(|(_, p)| p.kind == Kind::Door).map(|(s, p)| (s.at, p.open)).unwrap()
    };
    let (at, open) = door(&g);
    assert!(!open);
    let mut player = g.app.world_mut().resource_mut::<Player>();
    player.body.pos = [at[0] as f32 + 1.0, at[1] as f32, at[2] as f32 + 2.0];
    player.pitch = 0.0;
    g.steps(3);
    g.hold(KeyCode::KeyW, 30);
    assert!(g.feet().z > at[2] as f32 + 0.3, "closed");
    g.tip(KeyCode::Digit5);
    g.tap(0.5, 0.5);
    g.steps(1);
    assert!(door(&g).1);
    g.hold(KeyCode::KeyW, 15);
    assert!(g.feet().z < at[2] as f32 - 0.5, "inside: {} {at:?}", g.feet());
    assert!(g.get::<Blocks>().0.has_roof(g.feet().to_array()));
}

/// With the mouse there is a crosshair, so letting go builds at once.
#[test]
fn the_mouse_builds_without_asking() {
    let mut g = building_site("");
    g.app.world_mut().resource_mut::<Player>().pitch = -0.6;
    let (button, window) = (MouseButton::Left, g.window);
    for (state, floors) in [(ButtonState::Pressed, 0), (ButtonState::Released, 1)] {
        g.app.world_mut().write_message(bevy::input::mouse::MouseButtonInput { button, state, window });
        g.steps(3);
        assert_eq!(kinds(&g, Kind::Floor), floors);
    }
}

/// The stick has the lower left corner; above it a finger turns the view (and digs).
#[test]
fn the_stick_leaves_room_to_dig() {
    let mut g = Game::new("");
    g.steps(30);
    let pull = |g: &mut Game, y: f32| {
        let (feet, pitch) = (g.feet(), g.get::<Player>().pitch);
        g.touch(TouchPhase::Started, 0.2, y);
        g.touch(TouchPhase::Moved, 0.2, y - 0.15);
        g.steps(10);
        g.touch(TouchPhase::Ended, 0.2, y - 0.15);
        (g.feet().distance(feet) > 0.3, g.get::<Player>().pitch != pitch)
    };
    assert_eq!(pull(&mut g, 0.7), (true, false));
    g.steps(20);
    assert_eq!(pull(&mut g, 0.3), (false, true));
}

#[test]
fn a_house_becomes_a_home() {
    let mut g = building_site("");
    g.press("part8");
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    g.steps(2);
    let (at, _) = g.get::<Blocks>().0.parts().0.iter().find(|(_, p)| p.kind == Kind::Door).unwrap();
    let door = at.at;
    let mut player = g.app.world_mut().resource_mut::<Player>();
    player.body.pos = [door[0] as f32 + 1.0, door[1] as f32 + 0.2, door[2] as f32 - 0.6];
    (player.yaw, player.pitch) = (0.0, -0.7);
    g.steps(3);
    let home = |g: &Game| g.get::<Building>().home.clone();
    assert!(home(&g).ends_with("es fehlt: Bett, Licht"), "{}", home(&g));
    // Bed and torch stand on the boards.
    for item in ["bed", "torch"] {
        g.command(&format!("give {item} 1"));
        let id = |s: &Option<(bricks_world::Item, u32)>| s.is_some_and(|(i, _)| i.id() == item);
        let slot = g.get::<Bag>().items.slots.iter().position(|s| id(s));
        g.press(&format!("bar{}", slot.unwrap_or_else(|| panic!("no {item}"))));
        g.tap(0.5, 0.5);
        g.steps(1);
        g.app.world_mut().resource_mut::<Player>().yaw = 0.9;
        g.steps(1);
    }
    g.press("bar0");
    g.steps(2);
    assert!(home(&g).ends_with("1 Bett, 1 Licht, bewohnbar"), "{}", home(&g));
}

/// A small house of boards with these things in it (x and height from its corner, along the back
/// wall), and where that corner is.
fn furnished(g: &mut Game, things: &[(i32, i32, Block)]) -> [i32; 3] {
    // As if they had told what they are looking for.
    g.app.world_mut().resource_mut::<Tale>().story.met = 7;
    g.press("part8");
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    g.steps(2);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    let (door, _) = blocks.0.parts().0.iter().find(|(_, p)| p.kind == Kind::Door).unwrap();
    let [x, y, z] = [door.at[0] - 2, door.at[1], door.at[2] - 4];
    blocks.0.set(x, y, z, Block::BedHead);
    blocks.0.set(x, y, z + 1, Block::BedFoot);
    for &(dx, up, block) in things {
        assert!(blocks.0.set(x + dx, y + up, z, block));
    }
    g.steps(40);
    [x, y, z]
}

/// Goes to the only resident here and taps; returns the answer.
fn talk(g: &mut Game) -> String {
    if g.get::<Chat>().with.is_some() {
        g.press("bye");
        g.steps(2);
    }
    let world = g.app.world_mut();
    let at = world.query_filtered::<&Transform, With<Neighbour>>().single(world).unwrap().translation;
    let parts = &world.resource::<Blocks>().0.parts().0;
    let door = parts.iter().find(|(_, p)| p.kind == Kind::Door).unwrap().0.at[2] as f32;
    // From inside the house: the wall must not be between.
    let side = if at.z > door - 2.0 { -1.0 } else { 1.0 };
    let mut player = world.resource_mut::<Player>();
    player.body.pos = [at.x, at.y, at.z + 1.2 * side];
    (player.yaw, player.pitch) = (if side > 0.0 { 0.0 } else { std::f32::consts::PI }, -0.4);
    g.steps(2);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert!(g.get::<Chat>().with.is_some(), "nobody answers");
    g.get::<Chat>().line.clone()
}

#[test]
fn marla_moves_in_wishes_and_trades() {
    let query = "save&seed=4714";
    let mut g = building_site(query);
    let [x, y, z] = furnished(&mut g, &[]);
    assert!(g.get::<Residents>().0.is_empty(), "it is dark");
    let set = |g: &mut Game, [x, y, z]: [i32; 3], block| {
        g.app.world_mut().resource_mut::<Blocks>().0.set(x, y, z, block);
        g.steps(40);
    };
    set(&mut g, [x + 3, y + 1, z], Block::Torch);
    assert_eq!(g.get::<Residents>().0.iter().map(|r| r.who).collect::<Vec<_>>(), [Who::Marla]);
    assert_eq!(g.get::<Voice>().0, Some(Some("marla_einzug")));
    let (broken, placed) = (g.get::<Mining>().broken, g.get::<Mining>().placed);
    g.press("bar4");
    assert_eq!(talk(&mut g), Who::Marla.person().asks);
    assert_eq!(g.get::<Voice>().0, Some(Some("marla_wunsch")));
    assert!(!g.buttons().iter().any(|(n, _)| n == "trade0"), "no trade before");
    g.press("more");
    g.steps(1);
    assert_ne!(g.get::<Chat>().line, Who::Marla.person().asks);
    g.press("bye");
    g.steps(2);
    assert!(g.get::<Chat>().with.is_none());
    assert_eq!(g.get::<Voice>().0, Some(None), "silent after the talk");
    set(&mut g, [x + 1, y + 1, z + 4], Block::Torch);
    assert_eq!(talk(&mut g), Who::Marla.person().thanks);
    assert_eq!(g.count("boat"), 1);
    let planks = g.count("planks");
    g.press("trade0");
    g.steps(1);
    assert_eq!((g.count("planks"), g.get::<Chat>().line.as_str()), (planks, "Dafür brauche ich 6x Beeren."));
    g.command("give berries 6");
    g.press("trade0");
    g.steps(1);
    assert_eq!((g.count("planks"), g.count("berries")), (planks + 8, 0));
    assert_eq!((g.get::<Mining>().broken, g.get::<Mining>().placed), (broken, placed), "taps only talk");
    // She is still there tomorrow, until her bed is gone.
    g.steps(330);
    let mut g = Game::new(query);
    g.steps(60);
    assert!(g.get::<Residents>().0[0].happy);
    let world = g.app.world_mut();
    assert_eq!(world.query::<&Neighbour>().iter(world).count(), 1);
    set(&mut g, [x, y, z], Block::Air);
    let world = g.app.world_mut();
    assert_eq!(world.query::<&Neighbour>().iter(world).count(), 0);
    assert!(g.get::<Residents>().0[0].away);
    std::fs::remove_file(std::env::current_exe().unwrap().with_file_name("welt-4714.txt")).unwrap();
}

#[test]
fn a_long_log_book_has_several_leaves() {
    let mut g = Game::new("");
    let mut tale = g.app.world_mut().resource_mut::<Tale>();
    tale.story = bricks_world::Story { met: 7, sides: 0xFF, ..bricks_world::Story::after(6) };
    g.steps(2);
    let open = g.get::<Tale>().quests.iter().filter(|q| !q.done).count();
    assert!(open > 9, "{open}");
    g.tip(KeyCode::KeyJ);
    g.steps(2);
    let mut seen = std::collections::HashSet::new();
    for _ in 0..4 {
        let quests = g.buttons().into_iter().filter(|(n, _)| n.starts_with("quest:"));
        for (name, at) in quests.collect::<Vec<_>>() {
            assert!(at.y < 0.9, "{name} is below the page: {at}");
            seen.insert(name);
        }
        g.press("leaf");
        g.steps(2);
    }
    assert_eq!(seen.len(), open);
}

/// A room of 8 x 6 m with a bed, a torch and an open doorway to +z.
fn large_home(query: &str) -> (Game, [i32; 3]) {
    let mut g = building_site(query);
    let [x, y, z] = g.feet().to_array().map(|v| v.floor() as i32);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    // One room of 8 x 6 m with a doorway.
    for (dx, dz) in (-5..=4).flat_map(|dx| (-7..=0).map(move |dz| (dx, dz))) {
        let edge = dx == -5 || dx == 4 || dz == -7 || dz == 0;
        for up in 0..4 {
            let door = dz == 0 && dx == 2 && up < 2;
            if up == 3 || edge && !door {
                blocks.0.set(x + dx, y + up, z + dz, Block::Planks);
            }
        }
    }
    for (dx, up, dz, b) in
        [(-4, 0, -2, Block::BedHead), (-4, 0, -1, Block::BedFoot), (-4, 2, -5, Block::Torch)]
    {
        blocks.0.set(x + dx, y + up, z + dz, b);
    }
    (g, [x, y, z])
}

#[test]
fn marla_gets_a_board_and_what_is_left_of_the_ship() {
    let (mut g, [x, y, z]) = large_home("time=10");
    g.app.world_mut().resource_mut::<Tale>().story.met = Who::Marla.bit();
    let stand = |g: &mut Game| {
        let mut player = g.app.world_mut().resource_mut::<Player>();
        player.body.pos = [x as f32 + 0.5, y as f32, z as f32 - 3.0];
        (player.yaw, player.pitch) = (0.0, 0.0);
        g.steps(2);
    };
    stand(&mut g);
    g.steps(40);
    g.app.world_mut().resource_mut::<Residents>().0[0].happy = true;
    let wreck = |g: &Game| g.get::<Tale>().story.wreck;
    let ask = |g: &mut Game| {
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Marla, &mut Default::default());
        g.steps(3);
        let line = g.get::<Chat>().line.clone();
        g.press("bye");
        g.steps(2);
        line
    };
    assert!(ask(&mut g).contains("Wandtafel") && wreck(&g).asked && !wreck(&g).board);
    g.steps(2);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Board));

    g.command("give board 1");
    let slot = g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|(i, _)| i.id() == "board"));
    g.press(&format!("bar{}", slot.unwrap()));
    stand(&mut g);
    g.tap(0.5, 0.5);
    g.steps(40);
    assert_eq!((g.count("board"), g.get::<Blocks>().0.boards().len()), (0, 1));
    assert!(ask(&mut g).contains("Schuh") && wreck(&g).board);

    // The first piece lies on the bank at home.
    let [fx, _, fz] = bricks_world::wreck::find_place(731, 0);
    g.command(&format!("teleport {fx} {fz}"));
    g.steps(30);
    assert_eq!((wreck(&g).found, g.get::<Tale>().story.active), (1, Some(Goal::Find(1))));
    g.command(&format!("teleport {} {y} {}", x as f32 + 0.5, z as f32 - 3.0));
    g.steps(60);
    assert!(ask(&mut g).contains("linker Schuh"));
    assert_eq!(wreck(&g).hung, 1);

    // It comes off as one.
    let [cx, cy, cz] = g.get::<Blocks>().0.boards()[0].corner;
    assert_eq!(g.get::<Blocks>().0.board_at([cx, cy, cz]).len(), 8);
    g.command("set mining 1000");
    stand(&mut g);
    g.touch(TouchPhase::Started, 0.5, 0.5);
    (0..60).for_each(|_| g.steps((g.count("board") == 0) as usize));
    // Before the finger is lifted, which would hang it up again.
    assert_eq!((g.count("board"), g.get::<Blocks>().0.boards().len()), (1, 0));
}

#[test]
fn the_other_marla_moves_in_below_and_gets_what_sank() {
    let (mut g, [x, y, z]) = large_home("world=-1&time=10");
    let above = Resident { happy: true, ..Resident::new(Who::Marla, 0, [500, 9, 500]) };
    g.app.world_mut().resource_mut::<Residents>().0.push(above);
    let mut tale = g.app.world_mut().resource_mut::<Tale>();
    (tale.story.sides, tale.story.wreck) = (0b1111, SHIP.after(4));
    // A torch at the entrance, and a sky tree.
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    blocks.0.set(x + 3, y, z + 1, Block::Torch);
    blocks.0.set(x + 2, y, z + 9, Block::SkyTree);
    g.steps(60);
    let home = |g: &Game| g.get::<Residents>().0.iter().map(|r| r.world).collect::<Vec<_>>();
    assert_eq!(home(&g), [0], "nobody has told her yet");
    let nimm = Resident::new(Who::Nimm, -1, [600, 9, 600]);
    g.app.world_mut().resource_mut::<Residents>().0.push(nimm);
    g.steps(120);
    assert_eq!(home(&g), [0, -1, -1], "Marla stays at home");
    g.app.world_mut().resource_mut::<Residents>().0[2].happy = true;

    let ask = |g: &mut Game| {
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Mirror, &mut Default::default());
        g.steps(3);
        let line = g.get::<Chat>().line.clone();
        g.press("bye");
        g.steps(2);
        line
    };
    assert!(ask(&mut g).contains("tief gesunken"));
    g.steps(2);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Deep));
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    for [x, y, z] in blocks.0.board_cells([x - 1, y + 1, z - 6], [0, -1]).unwrap() {
        blocks.0.set(x, y, z, Block::Board);
    }
    g.steps(60);
    assert!(ask(&mut g).contains("dunkle Wandtafel"));
    g.app.world_mut().resource_mut::<Tale>().story.deep.found = 1;
    assert!(ask(&mut g).contains("Schiffsuhr"));
    assert!(g.get::<Tale>().story.has_clock());
}

#[test]
fn the_other_bolko_is_wound_up_and_moves_in() {
    let mut g = Game::new("seed=731&world=-1&time=10");
    let [he, shop] = bricks_world::iron::places(731);
    let near = |g: &mut Game, [x, y, z]: [i32; 3]| {
        g.command(&format!("teleport {} {y} {}", x as f32 + 0.5, z as f32 - 1.5));
        g.steps(60);
    };
    let stands = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query::<&Neighbour>();
        all.iter(world).find(|n| n.who == Who::Iron).map(|n| n.still)
    };
    near(&mut g, he);
    assert_eq!(stands(&mut g), None, "nobody knows Bolko yet");
    let nimm = Resident::new(Who::Nimm, -1, [600, 9, 600]);
    g.app.world_mut().resource_mut::<Residents>().0.push(nimm);
    g.app.world_mut().resource_mut::<Tale>().story.met = Who::Bolko.bit();
    g.steps(60);
    assert_eq!(stands(&mut g), Some(true));
    let ask = |g: &mut Game| {
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Iron, &mut Default::default());
        g.steps(3);
        g.get::<Chat>().line.clone()
    };
    assert_eq!(ask(&mut g), bricks_world::iron::STILL);
    g.press("bye");
    near(&mut g, shop);
    assert!(g.get::<Tale>().story.key && !g.get::<Tale>().story.is_wound());
    near(&mut g, he);
    let [first, needs] = Who::Iron.person().seeks;
    assert_eq!(ask(&mut g), first);
    g.press("more");
    g.steps(2);
    assert_eq!(stands(&mut g), Some(false));
    assert_eq!(g.get::<Chat>().line, needs);
    g.press("bye");
    assert_eq!(ask(&mut g), needs, "first things are said once");

    // He moves into a home with a workbench under a sky tree, and leaves his place.
    let (mut g, [x, y, z]) = large_home("world=-1&time=10");
    g.command("set bolko 2");
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    blocks.0.set(x + 2, y, z + 9, Block::SkyTree);
    blocks.0.set(x - 2, y, z - 6, Block::Workbench);
    g.steps(120);
    assert_eq!(
        g.get::<Residents>().0.iter().map(|r| (r.who, r.world)).collect::<Vec<_>>(),
        [(Who::Iron, -1)]
    );
    g.command("give tallow 4");
    assert_eq!(ask(&mut g), Who::Iron.person().thanks);
    g.press("bye");
    // The next time he explains how to build of iron.
    let said = bricks_world::story::SIDES.iter().find(|s| s.title == "Eisenwerk").unwrap().said;
    assert!(!g.get::<Tale>().story.has_ironwork());
    assert_eq!(ask(&mut g), said);
    assert!(g.get::<Tale>().story.has_ironwork());
    g.press("bye");
    g.command("give sky_shard 6");
    ask(&mut g);
    g.press("trade0");
    g.steps(1);
    assert_eq!((g.count("iron_sword"), g.count("sky_shard"), g.count("copper_sword")), (1, 0, 1));
}

#[test]
fn the_heavy_pieces_of_the_ship_help_below() {
    let mut g = Game::new("seed=731&world=-1&time=23");
    g.command("set deep 0");
    g.steps(3);
    let find = |g: &Game| g.get::<Tale>().story.sought()[1];
    assert_eq!(find(&g), Some(DEEP.first));
    let [x, y, z] = bricks_world::wreck::find_place(731, DEEP.first);
    // Two shades watch it at night; the clock is not there yet.
    g.command(&format!("teleport {} {}", x + 40, z));
    g.steps(120);
    let watch = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut beasts = world.query::<&Beast>();
        let posts = beasts.iter(world).filter(|b| matches!(b.1, Some(Home::Post(_))));
        posts.count()
    };
    assert_eq!(watch(&mut g), 2);
    g.command("set time 10");
    g.steps(60);
    assert_eq!(watch(&mut g), 0, "gone by day");
    g.command(&format!("teleport {x} {z}"));
    g.steps(5);
    assert_eq!((find(&g), g.get::<Tale>().story.deep.found), (Some(DEEP.first + 1), 1), "{y}");

    // The anchor: home once a day, only from below.
    let world = |g: &Game| g.get::<Blocks>().0.generator.world;
    let anchor = |g: &mut Game| g.buttons().iter().any(|(n, _)| n == "anchor");
    assert!(!anchor(&mut g), "not found yet");
    g.command("set deep 2");
    g.steps(2);
    g.press("anchor");
    g.steps(2);
    assert_eq!((world(&g), g.get::<Tale>().story.anchored), (0, true));
    g.command("world -2");
    g.steps(5);
    assert_eq!((world(&g), anchor(&mut g)), (-2, false), "only once");
    g.command("set time 5.9");
    g.steps(2);
    g.command("set time 6.1");
    g.steps(2);
    g.tip(KeyCode::KeyH);
    g.steps(2);
    assert_eq!(world(&g), 0, "again on the next morning");

    // Berta's shadow: nobody comes near Marla's home.
    g.command("set deep 3");
    g.command("world -2");
    g.steps(5);
    let bed = g.feet().to_array().map(|v| v.floor() as i32);
    g.app.world_mut().resource_mut::<Blocks>().0.set(bed[0], bed[1], bed[2], Block::BedHead);
    let marla = Resident { happy: true, ..Resident::new(Who::Mirror, -2, bed) };
    g.app.world_mut().resource_mut::<Residents>().0.push(marla);
    g.command("set time 23");
    g.steps(200);
    let world = g.app.world_mut();
    let bed = Vec3::from(bed.map(|v| v as f32));
    let mut beasts = world.query::<&Beast>();
    let far = beasts.iter(world).map(|b| bed.distance(b.0.body.pos.into()));
    assert!(far.fold(99.0, f32::min) > 60.0);
}

#[test]
fn bolko_makes_tools_of_granite() {
    let mut g = building_site("");
    furnished(&mut g, &[(2, 0, Block::Workbench), (3, 1, Block::Torch)]);
    g.press("bar4");
    g.command("set story 1");
    let hammers = g.count("hammer");
    assert_eq!(talk(&mut g), bricks_world::story::SIDES[0].said);
    g.steps(1);
    assert_eq!((g.count("hammer"), g.get::<Tale>().story.sides), (hammers + 1, 1));
    assert_eq!(talk(&mut g), Who::Bolko.person().asks);
    g.command("give granite 10");
    g.command("give stick 4");
    assert_eq!(talk(&mut g), Who::Bolko.person().thanks);
    assert_eq!((g.count("granite_pickaxe"), g.count("granite"), g.count("stick")), (1, 4, 0));
    g.press("trade2");
    g.steps(1);
    assert_eq!((g.count("granite_shovel"), g.count("granite")), (1, 0));
    // Once the lantern of the boat burns he makes clear glass for it.
    g.app.world_mut().resource_mut::<Tale>().story.talks = 4;
    assert_eq!(talk(&mut g), bricks_world::story::GLASS_ASKED);
    g.command("give silver_wood 7");
    assert_eq!(talk(&mut g), bricks_world::story::SIDES[1].said);
    g.steps(1);
    assert_eq!((g.count("silver_wood"), g.get::<Tale>().story.reach()), (1, [0, 3]));
    // And the plan of the oven, once Korbin wants bread.
    g.command("set korbin 5");
    let oven = bricks_world::story::SIDES.iter().find(|s| (s.goal)(Deed::Oven)).unwrap().said;
    assert_eq!(talk(&mut g), oven);
    g.steps(1);
    assert!(g.get::<Tale>().story.has(Deed::Oven) && talk(&mut g) != oven);
}

#[test]
fn korbin_opens_the_door_for_a_tree_and_comes_to_the_party_for_bread() {
    let mut g = Game::new("seed=731&time=10");
    let ask = |g: &mut Game| {
        if g.get::<Chat>().with.is_some() {
            g.press("bye");
        }
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Korbin, &mut Default::default());
        g.steps(4);
        g.get::<Chat>().line.clone()
    };
    let has = |g: &Game, deed| g.get::<Tale>().story.has(deed);
    let hidden = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query::<(&Neighbour, &Visibility)>();
        all.iter(world).find(|(n, _)| n.who == Who::Korbin).map(|(_, v)| *v == Visibility::Hidden)
    };
    let to = |g: &mut Game, [x, y, z]: [f32; 3]| {
        g.command(&format!("teleport {x} {y} {z}"));
        g.steps(90);
    };
    let [x, y, z] = bricks_world::korbin::signs(731)[0].map(|v| v as f32);
    to(&mut g, [x + 0.5, y, z + 1.5]);
    assert_eq!(g.get::<Tale>().story.signs, 1);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Signs && !q.done));
    // A sapling grows overnight, and nobody has asked for it yet: it counts all the same.
    let [fx, fy, fz] = g.feet().to_array().map(|v| v.floor() as i32);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    blocks.0.set(fx + 6, fy - 1, fz, Block::Grass);
    (0..8).for_each(|up| assert!(blocks.0.set(fx + 6, fy + up, fz, Block::Air)));
    blocks.0.set(fx + 6, fy, fz, Block::Sapling);
    for hour in [22, 7] {
        g.command(&format!("set time {hour}"));
        g.steps(3);
    }
    assert!(has(&g, Deed::Grown));
    g.app.world_mut().resource_mut::<Tale>().story.sides = 0;
    // He calls through the closed door by himself.
    let [x, y, z] = bricks_world::korbin::stands(731, false);
    to(&mut g, [x, y, z - 2.5]);
    assert_eq!((g.get::<Chat>().with, hidden(&mut g)), (Some(Who::Korbin), Some(true)));
    assert_eq!(g.get::<Chat>().line, bricks_world::korbin::DOOR);
    g.command("set korbin 2");
    assert_eq!(g.count("rake"), 0);
    ask(&mut g);
    assert_eq!((g.count("rake"), hidden(&mut g)), (1, Some(false)));
    g.command("give grain 3");
    ask(&mut g);
    assert!(has(&g, Deed::Grain) && !has(&g, Deed::Carrots));
    g.command("give carrot 1");
    ask(&mut g);
    assert_eq!((has(&g, Deed::Carrots), g.count("carrot_seeds")), (true, 3));
    g.press("bye");
    // Bread comes out of the oven only.
    g.command("set korbin 6");
    g.command("give workbench 1");
    g.command("give stone 12");
    g.command("give coal 2");
    let [x, y, z] = g.feet().to_array().map(|v| v.floor() as i32);
    g.app.world_mut().resource_mut::<Blocks>().0.set(x, y + 1, z - 3, Block::Workbench);
    let make = |g: &mut Game, item: &str| {
        g.tip(KeyCode::KeyE);
        g.press(&format!("recipe:{item}"));
        g.press("craft");
        g.tip(KeyCode::KeyE);
        g.count(item)
    };
    assert_eq!((make(&mut g, "oven"), make(&mut g, "bread")), (1, 0));
    g.app.world_mut().resource_mut::<Blocks>().0.set(x, y + 1, z - 3, Block::Oven);
    assert_eq!(make(&mut g, "bread"), 1);
    ask(&mut g);
    assert!(has(&g, Deed::Bread) && g.count("bread") == 0);
    g.press("bye");
    // That evening he sits with the others.
    for (i, who) in [Who::Marla, Who::Bolko, Who::Nimm].into_iter().enumerate() {
        let far = Resident::new(who, 0, [5000, 3, i as i32 * 900]);
        g.app.world_mut().resource_mut::<Residents>().0.push(far);
    }
    g.command("respawn");
    g.app.world_mut().resource_mut::<DayTime>().hours = 18.5;
    g.steps(60);
    assert!(sitting(&mut g).contains(&Who::Korbin), "{:?}", sitting(&mut g));
    assert_eq!(ask_at_the_fire(&mut g, Who::Korbin), Who::Korbin.person().party);
    g.steps(1);
    assert!(has(&g, Deed::Feast));
}

#[test]
fn hares_lead_to_the_last_carrots() {
    let mut g = Game::new("seed=731&world=3&time=10");
    let count = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Critter>().iter(world).filter(|c| c.0.leads.is_some()).count()
    };
    let [x, y, z] = bricks_world::korbin::hares(731);
    let to = format!("teleport {x} {y} {}", z + 9);
    g.command(&to);
    g.steps(90);
    assert_eq!(count(&mut g), 0, "not asked for yet");
    g.command("set korbin 4");
    g.steps(30);
    assert_eq!(count(&mut g), 3);
}

#[test]
fn nimm_likes_light_and_brings_presents() {
    let mut g = building_site("");
    let torches = [1, 2, 3].map(|x| (x, 1, Block::Torch));
    let [x, y, z] = furnished(&mut g, &torches);
    // Three lights are enough for Marla, she has to leave again.
    assert_eq!(g.get::<Residents>().0[0].who, Who::Marla);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    blocks.0.set(x, y, z, Block::Air);
    g.steps(40);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    blocks.0.set(x + 3, y + 2, z, Block::Torch);
    blocks.0.set(x, y, z, Block::BedHead);
    g.steps(40);
    g.press("bar4");
    assert_eq!(talk(&mut g), bricks_world::story::SIDES[2].said, "light for the boat");
    g.steps(1);
    assert!(g.get::<Tale>().story.reach()[0] < 0);
    // The house has a window from the start.
    assert_eq!(talk(&mut g), Who::Nimm.person().thanks);
    assert_eq!(g.count("glowcap"), 4);
    assert_eq!(talk(&mut g), bricks_world::story::SIDES[3].said, "a sky for those below");
    g.steps(1);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Sky));
    assert_eq!(talk(&mut g), "Das ist für dich.");
    assert_ne!(talk(&mut g), "Das ist für dich.");
    assert_eq!(g.count("glowcap"), 5);
    g.command("set time 23");
    g.steps(3);
    g.command("set time 7");
    g.steps(3);
    assert_eq!(talk(&mut g), "Das ist für dich.");
}

#[test]
fn a_sky_tree_brings_peace_and_nimm_moves_below() {
    let mut g = building_site("world=-1&time=10");
    let nimm = Resident { happy: true, ..Resident::new(Who::Nimm, 0, [500, 9, 500]) };
    g.app.world_mut().resource_mut::<Residents>().0.push(nimm);
    g.app.world_mut().resource_mut::<Tale>().story.sides = 0b1111;
    let torches = [(1, 1), (2, 1), (3, 1), (3, 2)].map(|(x, up)| (x, up, Block::Torch));
    furnished(&mut g, &torches);
    // Without Bolko, whose mirror image would stand near by.
    g.app.world_mut().resource_mut::<Tale>().story.met = Who::Nimm.bit();
    let home = |g: &Game| g.get::<Residents>().0.iter().map(|r| (r.who, r.world)).collect::<Vec<_>>();
    assert_eq!(home(&g), [(Who::Nimm, 0)], "nobody lives in the gloom");

    // Planted on the ground behind the player.
    g.command("give sky_tree 1");
    let slot =
        g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|s| s.0 == Item::Block(Block::SkyTree)));
    g.press(&format!("bar{}", slot.unwrap()));
    let mut player = g.app.world_mut().resource_mut::<Player>();
    (player.yaw, player.pitch) = (std::f32::consts::PI, -0.9);
    g.steps(2);
    g.tap(0.5, 0.5);
    g.steps(2);
    let trees = g.get::<Blocks>().0.peace.trees.clone();
    assert_eq!((trees.len(), g.count("sky_tree")), (1, 0));
    g.steps(120);
    assert_eq!(home(&g), [(Who::Nimm, -1)]);
    let blocks = &g.get::<Blocks>().0;
    assert!(blocks.stale.is_empty());
    let [x, _, z] = trees[0].0;
    let ground = |dx: i32| blocks.block(x + dx, blocks.generator.height(x + dx, z), z);
    assert!((10..24).all(|dx| ![Some(Block::GloomGrass), Some(Block::Mud)].contains(&ground(dx))));

    // Then the search for the others begins.
    g.steps(2);
    assert_eq!(talk(&mut g), bricks_world::story::SIDES[4].said);
    g.steps(2);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Seal(2)));

    // At night they keep away.
    g.command("set time 22");
    for _ in 0..400 {
        g.steps(1);
        let world = g.app.world_mut();
        let all: Vec<_> = world.query::<&Beast>().iter(world).map(|b| b.0.body.pos).collect();
        let peace = &world.resource::<Blocks>().0.peace;
        assert!(all.iter().all(|p| peace.depth([p[0], p[2]]) < 0.5), "{all:?}");
    }
}

#[test]
fn seals_are_guarded_and_open_the_gate() {
    let mut g = Game::new("seed=731&world=-1&time=10");
    let visit = |g: &mut Game, site: Site, [dx, dy, dz]: [f32; 3], [yaw, pitch]: [f32; 2]| {
        let [x, y, z] = site.place(731).map(|v| v as f32 + 0.5);
        g.command(&format!("teleport {} {} {}", x + dx, y + dy, z + dz));
        g.steps(60);
        let mut player = g.app.world_mut().resource_mut::<Player>();
        (player.yaw, player.pitch) = (yaw, pitch);
        g.steps(2);
    };
    // By day, and seen from a distance.
    visit(&mut g, Site::Fortress, [0.0, 1.0, 42.0], [0.0, 0.0]);
    let world = g.app.world_mut();
    let guards = world.query::<&Beast>().iter(world).filter(|b| b.0.kind == Creatures::Hooded).count();
    assert!(guards >= 3, "{guards}");
    let seals = |g: &Game| g.get::<Tale>().story.seals;
    visit(&mut g, Site::Fortress, [1.0, 9.0, -11.0], [0.0, -0.1]);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert_eq!(seals(&g), 1);
    let [x, y, z] = Site::Fortress.place(731);
    assert_eq!(g.get::<Blocks>().0.block(x + 1, y + 10, z - 13), Some(Block::Air));

    // The gate keeps what it has got, and opens with all three.
    visit(&mut g, Site::Gate, [0.0, 1.0, 0.0], [0.0, 0.0]);
    let [x, y, z] = Site::Gate.place(731);
    let door = |g: &Game| g.get::<Blocks>().0.block(x, y + 2, z - 3);
    g.tap(0.5, 0.5);
    g.steps(200);
    assert_eq!(door(&g), Some(Block::Runestone));
    g.app.world_mut().resource_mut::<Tale>().story.seals = 7;
    g.tap(0.5, 0.5);
    g.steps(200);
    assert_eq!(door(&g), Some(Block::Air));
    visit(&mut g, Site::Gate, [0.0, 1.0, -7.5], [0.0, 0.25]);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert_eq!(g.get::<Tale>().story.reach()[0], -2);
}

#[test]
fn lumm_follows_the_light_out_of_the_mine() {
    let mut g = Game::new("seed=731&world=-2&time=10");
    let [ox, oy, oz] = Site::Mine.place(731);
    let go = |g: &mut Game, [x, y, z]: [i32; 3]| {
        let at = [ox + x, oy + y, oz + z].map(|v| v as f32 + 0.5);
        g.command(&format!("teleport {} {} {}", at[0], at[1] - 0.45, at[2]));
        g.steps(8);
    };
    let lumm = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query::<(&Neighbour, &Transform)>();
        let found = all.iter(world).find(|(n, _)| n.who == Who::Lumm);
        found.map(|(n, tf)| (tf.translation, n.seat.is_some()))
    };
    go(&mut g, [0, 1, 20]);
    g.steps(60);
    // Behind the rubble; the player has dug a way.
    for x in -21..=-12 {
        for y in [-13, -12] {
            g.app.world_mut().resource_mut::<Blocks>().0.set(ox + x, oy + y, oz - 32, Block::Air);
        }
    }
    go(&mut g, [-22, -13, -32]);
    g.steps(40);
    let (at, _) = lumm(&mut g).expect("Lumm is in the mine");
    assert!(at.distance(g.feet()) < 4.0, "{at}");
    g.app.world_mut().resource_mut::<Chat>().greet(Who::Lumm, &mut Default::default());
    g.steps(3);
    assert!(g.get::<Tale>().story.led);
    assert!(g.get::<Chat>().line.contains("Fackeln"));
    // Nobody walks in the dark.
    for x in [-20, -18, -16, -14, -12, -10] {
        go(&mut g, [x, -13, -32]);
    }
    g.steps(60);
    let (dark, _) = lumm(&mut g).unwrap();
    assert!(dark.distance(at) < 1.5, "{dark}");
    g.app.world_mut().resource_mut::<Blocks>().0.set(ox - 15, oy - 13, oz - 30, Block::Torch);
    g.app.world_mut().resource_mut::<Terrain>().changed([ox - 15, oy - 13, oz - 30]);
    g.steps(90);
    let (lit, _) = lumm(&mut g).unwrap();
    assert!(lit.distance(at) > 4.0, "{lit}");
    // Out into the open: sits down at the fire and tells what comes next.
    let world = g.app.world_mut();
    let mut all = world.query::<(&mut Neighbour, &mut Transform)>();
    for (mut n, mut tf) in all.iter_mut(world).filter(|(n, _)| n.who == Who::Lumm) {
        tf.translation = Vec3::new(ox as f32 + 0.5, oy as f32 + 1.0, oz as f32 + 8.5);
        n.post = Some(tf.translation);
    }
    go(&mut g, [0, 1, 11]);
    g.steps(400);
    assert!(g.get::<Tale>().story.is_free(Who::Lumm));
    assert!(lumm(&mut g).unwrap().1, "at the fire");
}

#[test]
fn fenn_comes_out_once_the_pictures_are_painted_again() {
    let mut g = Game::new("seed=731&world=-3&time=10");
    let [ox, oy, oz] = Site::Cave.place(731);
    // Stands there and looks along x or z.
    let go = |g: &mut Game, [x, y, z]: [i32; 3], yaw: f32| {
        let at = [ox + x, oy + y, oz + z].map(|v| v as f32 + 0.5);
        g.command(&format!("teleport {} {} {}", at[0], at[1] - 0.45, at[2]));
        g.steps(8);
        let mut player = g.app.world_mut().resource_mut::<Player>();
        (player.yaw, player.pitch) = (yaw, 0.0);
        g.steps(2);
        g.tap(0.5, 0.5);
        g.steps(3);
    };
    let fenn = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query::<(&Neighbour, &Transform)>();
        let found = all.iter(world).find(|(n, _)| n.who == Who::Fenn);
        found.map(|(n, tf)| (tf.translation, n.seat.is_some()))
    };
    let talk = |g: &mut Game| {
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Fenn, &mut Default::default());
        g.steps(3);
        g.get::<Chat>().line.clone()
    };
    let west = std::f32::consts::FRAC_PI_2;
    go(&mut g, [0, 1, 20], 0.0);
    g.steps(60);
    // A door with three hands is paint, the one with four opens.
    let is_open = |g: &Game, z: i32| g.get::<Blocks>().0.block(ox - 9, oy - 12, oz + z) == Some(Block::Air);
    go(&mut g, [-7, -13, -28], west);
    assert!(!is_open(&g, -28));
    go(&mut g, [-7, -13, -37], west);
    assert!(is_open(&g, -37));
    go(&mut g, [-30, -13, -37], west);
    g.steps(40);
    let (at, _) = fenn(&mut g).expect("Fenn is in the cave");
    assert!(at.distance(g.feet()) < 4.0, "{at}");
    assert!(talk(&mut g).contains("Leuchtpilz") && !g.get::<Tale>().story.led);
    g.press("bye");
    g.steps(3);
    // Without colour nothing happens, then one mushroom for each.
    go(&mut g, [-15, -13, -38], 0.0);
    assert_eq!(g.get::<Tale>().story.painted, 0);
    g.command("give glowcap 3");
    for (i, (x, z, yaw)) in [(-15, -38, 0.0), (-19, -36, 2.0 * west), (-23, -38, 0.0)].into_iter().enumerate()
    {
        go(&mut g, [x, -13, z], yaw);
        assert_eq!((g.get::<Tale>().story.painted, g.count("glowcap")), ((2 << i) - 1, 2 - i as u32));
    }
    go(&mut g, [-30, -13, -37], west);
    talk(&mut g);
    assert!(g.get::<Tale>().story.led);
    g.press("bye");
    g.steps(3);
    // Comes along without any light, and sits down at the fire outside.
    for x in -29..=-16 {
        go(&mut g, [x, -13, -37], -west);
    }
    g.steps(60);
    assert!(fenn(&mut g).unwrap().0.distance(at) > 5.0);
    let world = g.app.world_mut();
    let mut all = world.query::<(&mut Neighbour, &mut Transform)>();
    for (mut n, mut tf) in all.iter_mut(world).filter(|(n, _)| n.who == Who::Fenn) {
        tf.translation = Vec3::new(ox as f32 + 0.5, oy as f32 + 1.0, oz as f32 + 8.5);
        n.post = Some(tf.translation);
    }
    // Both at once, or Fenn is left behind.
    let outside = [ox as f32 + 0.5, oy as f32 + 1.0, oz as f32 + 11.5];
    g.app.world_mut().resource_mut::<Player>().body.pos = outside;
    g.steps(60);
    assert!(g.get::<Tale>().story.is_free(Who::Fenn) && fenn(&mut g).unwrap().1);
}

#[test]
fn the_star_hammer_breaks_what_nothing_else_does() {
    let mut g = Game::new("seed=731&world=-3&time=10&fly");
    let go = |g: &mut Game, site: Site, [x, y, z]: [f32; 3], [yaw, pitch]: [f32; 2]| {
        let [ox, oy, oz] = site.place(731).map(|v| v as f32 + 0.5);
        g.command(&format!("teleport {} {} {}", ox + x, oy + y, oz + z));
        g.steps(60);
        let mut player = g.app.world_mut().resource_mut::<Player>();
        (player.yaw, player.pitch) = (yaw, pitch);
        g.steps(2);
    };
    go(&mut g, Site::Crater, [0.0, -5.0, 3.6], [0.0, -0.3]);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert_eq!(g.count("star_hammer"), 1);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert_eq!(g.count("star_hammer"), 1, "one is enough");
    // The closed chamber in the fortress.
    g.command("world -1");
    // It came along in the chest.
    g.command("give star_hammer 1");
    g.steps(120);
    go(&mut g, Site::Fortress, [1.0, 1.0, -8.0], [0.0, 0.0]);
    let [x, y, z] = Site::Fortress.place(731);
    // At the height of the eyes.
    let wall = |g: &Game| g.get::<Blocks>().0.block(x + 1, y + 3, z - 11);
    assert_eq!(wall(&g), Some(Block::Runestone));
    let dig = |g: &mut Game| {
        g.touch(TouchPhase::Started, 0.5, 0.5);
        g.steps(260);
        g.touch(TouchPhase::Ended, 0.5, 0.5);
        g.steps(3);
    };
    g.press("bar1");
    dig(&mut g);
    assert_eq!(wall(&g), Some(Block::Runestone), "not by hand");
    let slot = g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|(i, _)| i == Item::StarHammer));
    g.press(&format!("bar{}", slot.unwrap()));
    dig(&mut g);
    assert_eq!(wall(&g), Some(Block::Air));
    assert!(!g.get::<Tale>().story.side_deed_is_new(Deed::Vault(0)));
    assert!(g.get::<Tale>().story.side_deed_is_new(Deed::Vault(1)));
}

#[test]
fn ilk_is_free_once_the_song_is_played_on_the_crystals() {
    let mut g = Game::new("seed=731&world=-4&time=10");
    let [ox, oy, oz] = Site::Hall.place(731);
    let ilk = |g: &mut Game| {
        let world = g.app.world_mut();
        let mut all = world.query::<(&Neighbour, &Transform)>();
        let found = all.iter(world).find(|(n, _)| n.who == Who::Ilk);
        found.map(|(n, tf)| (tf.translation, n.seat.is_some()))
    };
    let stand = [ox as f32 + 0.5, oy as f32 + 1.05, oz as f32 - 19.5];
    g.command(&format!("teleport {} {} {}", stand[0], stand[1], stand[2]));
    g.steps(80);
    let crystals = g.get::<Blocks>().0.ruins[0].crystals.clone();
    assert!(ilk(&mut g).unwrap().0.distance(Vec3::from(stand)) < 15.0);
    // Looks at one and touches it.
    let touch = |g: &mut Game, i: usize| {
        let to = Vec3::from(crystals[i].map(|v| v as f32)) + Vec3::new(0.5, 2.0, 0.5);
        let mut player = g.app.world_mut().resource_mut::<Player>();
        let d = to - Vec3::from(player.body.pos) - Vec3::Y * 1.62;
        (player.yaw, player.pitch) = ((-d.x).atan2(-d.z), d.y.atan2(d.x.hypot(d.z)));
        g.steps(2);
        g.tap(0.5, 0.5);
        g.steps(3);
    };
    let talk = |g: &mut Game| {
        // Up the steps, or it is too far.
        g.command(&format!("teleport {} {} {}", stand[0], stand[1] + 2.0, stand[2] - 9.5));
        g.steps(3);
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Ilk, &mut Default::default());
        g.steps(3);
        let line = g.get::<Chat>().line.clone();
        g.press("bye");
        g.steps(3);
        line
    };
    assert!(talk(&mut g).contains("Reihenfolge") && !g.get::<Tale>().story.led);
    let is_open = |g: &Game| g.get::<Blocks>().0.block(ox, oy + 3, oz - 31) == Some(Block::Air);
    g.command(&format!("teleport {} {} {}", stand[0], stand[1], stand[2]));
    // A wrong one first, then the three rounds.
    touch(&mut g, 0);
    for round in [3, 4, 5] {
        assert!(!is_open(&g));
        SONG[..round].iter().for_each(|&i| touch(&mut g, i));
    }
    assert!(is_open(&g) && g.get::<Tale>().story.is_sung());
    assert!(!g.get::<Tale>().story.is_free(Who::Ilk));
    assert!(talk(&mut g).contains("Dann gehen wir") && g.get::<Tale>().story.led);
    let world = g.app.world_mut();
    let mut all = world.query::<(&mut Neighbour, &mut Transform)>();
    for (mut n, mut tf) in all.iter_mut(world).filter(|(n, _)| n.who == Who::Ilk) {
        tf.translation = Vec3::new(ox as f32 + 0.5, oy as f32 + 1.0, oz as f32 + 8.5);
        n.post = Some(tf.translation);
    }
    g.app.world_mut().resource_mut::<Player>().body.pos =
        [ox as f32 + 0.5, oy as f32 + 1.0, oz as f32 + 11.5];
    g.steps(60);
    assert!(g.get::<Tale>().story.is_free(Who::Ilk) && ilk(&mut g).unwrap().1);
}

#[test]
fn a_door_makes_a_home_of_stones() {
    let mut g = building_site("");
    let [x, y, z] = g.feet().to_array().map(|v| v.round() as i32);
    // Six blocks deep in front of the player, a way in of two metres.
    let (x0, z0) = (x - 3, z - 10);
    let mut blocks = g.app.world_mut().resource_mut::<Blocks>();
    for (dx, dy, dz) in (0..6 * 4 * 6).map(|i| (i % 6, i / 36, i / 6 % 6)) {
        let shell = dx % 5 == 0 || dz % 5 == 0 || dy == 3;
        if shell && !(dz == 5 && dy < 3 && (2..4).contains(&dx)) {
            blocks.0.set(x0 + dx, y + dy, z0 + dz, Block::Stone);
        }
    }
    let mut player = g.app.world_mut().resource_mut::<Player>();
    player.body.pos = [x as f32, y as f32, z0 as f32 + 8.5];
    (player.yaw, player.pitch) = (0.0, -0.5);
    g.press("part3");
    g.steps(3);
    let home = |g: &Game| g.get::<Building>().home.clone();
    assert_eq!(home(&g), "");
    g.tap(0.5, 0.5);
    g.steps(1);
    g.push(Button::Build);
    g.steps(3);
    assert_eq!(kinds(&g, Kind::Door), 1);
    // Looking at the door from outside.
    g.app.world_mut().resource_mut::<Player>().pitch = -0.2;
    g.steps(2);
    assert!(home(&g).starts_with("Zuhause: ") && home(&g).ends_with("Bett, Licht"), "{}", home(&g));
}

#[test]
fn towers_are_pulled_up_and_carry_torches() {
    let mut g = building_site("");
    g.command("give planks 400");
    g.press("part10");
    g.steps(1);
    g.press("part11");
    g.press("part8");
    g.touch(TouchPhase::Started, 0.5, 0.6);
    g.steps(12);
    // The finger goes up: three storeys.
    g.touch(TouchPhase::Moved, 0.5, 0.1);
    g.touch(TouchPhase::Ended, 0.5, 0.1);
    g.steps(1);
    g.push(Button::Build);
    g.steps(1);
    assert_eq!((kinds(&g, Kind::Cone), kinds(&g, Kind::RoundDoor)), (4, 1));
    let storeys = kinds(&g, Kind::Spiral) + 1;
    assert!(storeys >= 3, "{storeys}");
    assert!(g.get::<Blocks>().0.parts().0.values().all(|p| p.paint == 1));
    // A torch in the hand goes onto the wall.
    g.command("give torch 5");
    let slot = g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|(i, _)| i.id() == "torch"));
    let slot = slot.unwrap();
    g.press(&format!("bar{slot}"));
    // In front of a piece of wall beside the door, looking at it.
    let parts = &g.get::<Blocks>().0.parts().0;
    let door = parts.iter().find(|(_, p)| p.kind == Kind::RoundDoor).map(|(s, p)| (s.at, p.turn)).unwrap();
    let [x, y, z] = bricks_world::round::centre(door.0, door.1);
    let angle = ((door.1 + 1) as f32 * 90.0 + 45.0).to_radians();
    let mut player = g.app.world_mut().resource_mut::<Player>();
    player.body.pos = [x as f32 + 4.0 * angle.cos(), y as f32, z as f32 - 4.0 * angle.sin()];
    (player.yaw, player.pitch) = (angle + std::f32::consts::FRAC_PI_2, 0.0);
    g.steps(2);
    let placed = g.get::<Mining>().placed;
    g.tap(0.5, 0.45);
    g.steps(1);
    assert_eq!((g.get::<Mining>().placed, g.count("torch")), (placed + 1, 4));
}

/// On a PC everything in the row is reached with the wheel, also the switches at its end.
#[test]
fn finished_buildings_are_chosen_with_the_wheel() {
    let mut g = building_site("");
    g.command("give planks 900");
    let turn = |g: &mut Game, notches: usize| {
        for _ in 0..notches {
            let (window, unit) = (g.window, bevy::input::mouse::MouseScrollUnit::Line);
            let phase = TouchPhase::Moved;
            let wheel = bevy::input::mouse::MouseWheel { unit, x: 0.0, y: -1.0, window, phase };
            g.app.world_mut().write_message(wheel);
            g.steps(2);
        }
    };
    let row = |g: &Game| {
        let b = g.get::<Building>();
        (b.set, b.chosen, b.paint)
    };
    turn(&mut g, 10);
    g.tap(0.5, 0.6);
    assert_eq!(row(&g), (1, 0, 0), "round parts");
    turn(&mut g, 10);
    g.tap(0.5, 0.6);
    assert_eq!(row(&g), (2, 0, 0), "finished buildings");
    turn(&mut g, 9);
    g.tap(0.5, 0.6);
    assert_eq!(row(&g), (2, 9, 1), "colours");
    g.command("set bolko 3");
    g.steps(2);
    for paint in [2, 0, 1] {
        g.tap(0.5, 0.6);
        assert_eq!(row(&g), (2, 9, paint), "with ironwork there are three");
    }
    assert!(g.get::<Blocks>().0.parts().0.is_empty(), "nothing built so far");
    // From there on to the first one, then to the house with two storeys.
    turn(&mut g, 4);
    g.tip(KeyCode::KeyQ);
    assert_eq!(g.get::<Building>().turn, 1);
    g.press("part12");
    g.steps(2);
    assert_eq!(g.get::<Building>().turn, 2);
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    g.steps(2);
    assert_eq!((kinds(&g, Kind::Stairs), kinds(&g, Kind::Door)), (1, 2));
}

#[test]
fn the_showcase_can_be_visited() {
    let mut g = Game::new("");
    g.command("bauten");
    assert_eq!(g.world(), bricks_world::showcase::SHOWCASE);
    g.steps(60);
    let feet = g.feet();
    assert!(feet.y >= 3.0 && kinds(&g, Kind::Turret) > 5, "{feet}");
    g.command("respawn");
    assert_eq!((g.world(), kinds(&g, Kind::Turret)), (0, 0));
}

#[test]
fn boards_run_out_and_buildings_are_saved() {
    let query = "save&seed=4712";
    let mut g = building_site(query);
    g.press("part8");
    g.app.world_mut().resource_mut::<Bag>().items.remove(bricks_world::Item::Block(Block::Planks), 81);
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    g.steps(1);
    assert_eq!((kinds(&g, Kind::Floor), g.count("planks")), (4, 2), "only as far as they last");
    g.command("give planks 99");
    g.tap(0.5, 0.6);
    g.steps(1);
    g.push(Button::Build);
    g.steps(40);
    assert_eq!((kinds(&g, Kind::Door), kinds(&g, Kind::Roof)), (1, 4), "and it goes on");
    let built = g.get::<Blocks>().0.buildings.clone();
    let g = Game::new(query);
    assert_eq!(g.get::<Blocks>().0.buildings, built);
    std::fs::remove_file(std::env::current_exe().unwrap().with_file_name("welt-4712.txt")).unwrap();
}

#[test]
fn a_saved_game_goes_on() {
    // A seed of its own, so no other test writes this file.
    let query = "save&seed=4711";
    let mut g = Game::new(query);
    g.command("give stone 7");
    g.hold(KeyCode::KeyW, 20);
    g.tap(0.5, 0.8);
    g.steps(40);
    assert!(g.get::<SaveState>().count > 0 && g.get::<Mining>().placed == 1);
    let (feet, edits) = (g.feet(), g.get::<Blocks>().0.edits.clone());
    let g = Game::new(query);
    assert!(g.feet().distance(feet) < 0.2 && g.count("stone") == 6);
    assert!(g.get::<Blocks>().0.edits == edits && !edits.is_empty());
    let file = std::env::current_exe().unwrap().with_file_name("welt-4711.txt");
    std::fs::remove_file(file).unwrap();
}

/// Types text like on a keyboard, letters that are keys of the game too.
fn type_name(g: &mut Game, name: &str) {
    for c in name.chars() {
        let key = if c == 'P' { KeyCode::KeyP } else { KeyCode::F24 };
        let c = c.to_string();
        g.send_key(key, Key::Character(c.as_str().into()), Some(&c), ButtonState::Pressed);
        g.steps(1);
        g.send_key(key, Key::Character(c.as_str().into()), None, ButtonState::Released);
    }
    g.steps(1);
}

#[test]
fn worlds_have_names_and_can_be_changed() {
    let query = "save&seed=4713";
    let mut g = Game::new(query);
    g.command("give stone 7");
    let enter = |g: &mut Game| {
        g.send_key(KeyCode::Enter, Key::Enter, None, ButtonState::Pressed);
        g.steps(3);
    };
    let list = |g: &mut Game| {
        g.tip(KeyCode::KeyP);
        g.press("worlds");
        g.steps(2);
    };
    list(&mut g);
    g.press("rename:welt-4713");
    g.steps(2);
    for _ in 0..30 {
        g.send_key(KeyCode::Backspace, Key::Backspace, None, ButtonState::Pressed);
    }
    type_name(&mut g, "Pier/7");
    enter(&mut g);
    assert_eq!(g.get::<SaveState>().name, "Pier/7", "neither pause nor console took the keys");
    g.press("new");
    g.steps(2);
    type_name(&mut g, "b");
    enter(&mut g);

    let mut g = Game::new(query);
    let new = g.get::<SaveState>().slot.clone();
    assert!(new.starts_with("welt-n") && g.get::<SaveState>().name.ends_with('b'), "{new}");
    assert!(g.count("stone") == 0 && g.get::<Tale>().story.told == 0, "a game from the beginning");
    list(&mut g);
    g.press("play:welt-4713");
    g.steps(2);
    let g = Game::new(query);
    assert_eq!((g.get::<SaveState>().slot.as_str(), g.count("stone")), ("welt-4713", 7));
    for name in ["welt-4713", "aktuell-4713", &new] {
        std::fs::remove_file(std::env::current_exe().unwrap().with_file_name(format!("{name}.txt"))).unwrap();
    }
}

#[test]
fn menus_stop_the_game_and_close_with_a_tap_beside_them() {
    let mut g = Game::new("menu");
    // Opened by the parameter, which shows the buttons.
    g.tip(KeyCode::KeyG);
    let hours = |g: &Game| g.get::<DayTime>().hours;
    for button in ["bag", "quests", "gfx"] {
        let open =
            |g: &Game| g.get::<Bag>().open || g.get::<Tale>().open() || g.get::<crate::gfx::Graphics>().open;
        if button == "gfx" {
            g.tip(KeyCode::KeyG);
        } else {
            g.press(button);
        }
        g.steps(3);
        let before = hours(&g);
        g.steps(20);
        assert!(open(&g) && hours(&g) == before, "{button}: time stands still");
        g.tap(0.5, 0.45);
        g.steps(1);
        assert!(open(&g), "{button}: a tap on it");
        g.tap(0.01, 0.6);
        g.steps(5);
        assert!(!open(&g) && hours(&g) > before, "{button}: goes on");
    }
}

#[test]
fn lands_above_home_have_what_flutters_there() {
    use crate::flutter::{Flyer, Kind};
    let there = |g: &mut Game, kind: Kind| {
        let world = g.app.world_mut();
        let mut all = world.query::<(&Flyer, &Visibility)>();
        all.iter(world).filter(|(f, v)| f.kind == kind && **v != Visibility::Hidden).count()
    };
    let mut g = Game::new("seed=731&world=2&time=10&cam=262,10,83,0,0");
    g.steps(5);
    assert!(there(&mut g, Kind::Butterfly) > 10 && there(&mut g, Kind::Petal) > 20);
    assert_eq!(there(&mut g, Kind::Firefly), 0);
    // Not at home.
    g.command("world 0");
    g.steps(5);
    assert_eq!(there(&mut g, Kind::Butterfly) + there(&mut g, Kind::Petal), 0);
    let mut g = Game::new("seed=731&world=4&time=23&cam=672,9,585,0,0");
    g.steps(5);
    assert!(there(&mut g, Kind::Firefly) > 10);
    assert_eq!(there(&mut g, Kind::Butterfly) + there(&mut g, Kind::Petal), 0);
}

#[test]
fn leaves_come_down_after_the_trunk_is_gone() {
    let mut g = Game::new("save&seed=4717");
    // A tree with room to stand in front of it, and its trunk from below.
    let (x, y, z, trunk) = {
        let world = &g.get::<Blocks>().0;
        let is = |x, y, z, b| world.block(x, y, z) == Some(b);
        let spots = (-60..60).flat_map(|z| (-60..60).map(move |x| [x, z]));
        let [hx, _, hz] = g.feet().to_array().map(|v| v as i32);
        let found = spots.map(|[x, z]| (hx + x, world.generator.height(hx + x, hz + z) + 1, hz + z));
        let mut found = found.filter(|&(x, y, z)| {
            is(x, y, z, Block::Wood)
                && (1..3).all(|d| {
                    world.generator.height(x, z + d) + 1 == y
                        && (0..2).all(|up| is(x, y + up, z + d, Block::Air))
                })
        });
        let (x, y, z) = found.next().expect("a tree");
        (x, y, z, (y..).take_while(|&y| is(x, y, z, Block::Wood)).count() as i32)
    };
    for up in 1..trunk {
        g.app.world_mut().resource_mut::<Blocks>().0.dig([x, y + up, z]);
    }
    g.command("set mining 50");
    g.command(&format!("teleport {} {}", x, z + 2));
    let mut player = g.app.world_mut().resource_mut::<Player>();
    (player.yaw, player.pitch) = (0.0, -0.6);
    let left = |g: &Game| {
        let world = &g.get::<Blocks>().0;
        world.loose_leaves([x, z]).len()
    };
    assert_eq!(left(&g), 0, "one block holds the crown");
    g.touch(TouchPhase::Started, 0.5, 0.5);
    g.steps(12);
    g.touch(TouchPhase::Ended, 0.5, 0.5);
    let all = left(&g);
    assert!(all > 10, "{all} leaves, {:?}", g.get::<Blocks>().0.block(x, y, z));
    let changes = g.get::<Blocks>().0.changes;
    g.steps(12 * 30);
    assert_eq!(g.get::<Blocks>().0.changes, changes, "nobody looks through the world for every leaf");
    let half = left(&g);
    assert!(half > all / 3 && half < all * 4 / 5, "{half} of {all} after 12 s");
    let world = g.app.world_mut();
    assert!(world.query::<&crate::leaves::Leaf>().iter(world).count() > 5, "sail through the air");

    // The rest falls after a break.
    let mut g = Game::new("save&seed=4717");
    assert!(left(&g) > 0);
    let changes = g.get::<Blocks>().0.changes;
    g.steps(31 * 30);
    assert_eq!(left(&g), 0);
    assert_eq!(g.get::<Blocks>().0.changes, changes + 1, "once at the end");
    g.steps(12 * 30);
    let world = g.app.world_mut();
    assert_eq!(world.query::<&crate::leaves::Leaf>().iter(world).count(), 0);
    let file = std::env::current_exe().unwrap().with_file_name("welt-4717.txt");
    std::fs::remove_file(file).unwrap();
}

/// Goes to somebody who sits at the fire and taps; returns the answer.
fn ask_at_the_fire(g: &mut Game, who: Who) -> String {
    if g.get::<Chat>().with.is_some() {
        g.press("bye");
        g.steps(2);
    }
    let world = g.app.world_mut();
    let mut all = world.query::<(&Neighbour, &Transform)>();
    let at = |(n, tf): (&Neighbour, &Transform)| (n.who == who).then_some((tf.translation, n.seat?.1));
    let (at, yaw) = all.iter(world).find_map(at).unwrap_or_else(|| panic!("no {who:?} at the fire"));
    // From in front of the bench, next to the fire.
    let front = at - Vec3::new(yaw.sin(), 0.0, yaw.cos()) * 1.2;
    let mut player = world.resource_mut::<Player>();
    player.body.pos = [front.x, (at.y + 0.5).floor(), front.z];
    (player.yaw, player.pitch) = (yaw + std::f32::consts::PI, -0.35);
    g.steps(2);
    g.tap(0.5, 0.5);
    g.steps(2);
    assert_eq!(g.get::<Chat>().with, Some(who), "nobody answers");
    g.get::<Chat>().line.clone()
}

fn sitting(g: &mut Game) -> Vec<Who> {
    let world = g.app.world_mut();
    let all = world.query::<&Neighbour>().iter(world).filter(|n| n.seat.is_some()).map(|n| n.who).collect();
    all
}

#[test]
fn marla_waits_at_the_fire_and_gets_a_home() {
    let mut g = building_site("time=17");
    let (marla, set_hour) = (Who::Marla.person(), |g: &mut Game, hour: f32| {
        g.app.world_mut().resource_mut::<DayTime>().hours = hour;
        g.steps(60);
    });
    let [x, y, z] = furnished(&mut g, &[(3, 1, Block::Torch)]);
    // A new game: she lives nowhere and has told nothing.
    g.app.world_mut().resource_mut::<Residents>().0.clear();
    let mut tale = g.app.world_mut().resource_mut::<Tale>();
    (tale.story.met, tale.story.moved, tale.story.housed) = (0, 0, false);
    g.steps(60);
    assert!(g.get::<Residents>().0.is_empty() && g.get::<Tale>().story.housed, "a home, but nobody knows it");
    // She and not Bolko, who might come too with a home there.
    g.app.world_mut().resource_mut::<Tale>().story.housed = false;
    assert_eq!(sitting(&mut g), []);
    // Not the hammer.
    g.press("bar4");
    g.app.world_mut().resource_mut::<Blocks>().0.set(x + 3, y + 1, z, Block::Air);
    g.command("respawn");
    set_hour(&mut g, 18.5);
    assert_eq!(sitting(&mut g), [Who::Marla]);
    // She still drifts on the river.
    g.steps(900);
    assert_eq!(ask_at_the_fire(&mut g, Who::Marla), marla.seeks[0]);
    assert_eq!(g.get::<Tale>().story.met, 0, "not told yet");
    g.press("more");
    g.steps(2);
    assert_eq!(g.get::<Chat>().line, marla.seeks[1]);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Guest(Who::Marla) && !q.done));
    assert_eq!(ask_at_the_fire(&mut g, Who::Marla), marla.again);
    // Without its benches nobody comes, and the log book tells why.
    let place = g.get::<Blocks>().0.fireside();
    for [x, y, z] in &place.seats {
        g.app.world_mut().resource_mut::<Blocks>().0.set(*x, *y, *z, Block::Air);
    }
    g.steps(60);
    assert_eq!(sitting(&mut g), []);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Fireside));
    for [x, y, z] in &place.seats {
        g.app.world_mut().resource_mut::<Blocks>().0.set(*x, *y, *z, Block::Bench);
    }
    g.steps(60);
    assert_eq!(sitting(&mut g), [Who::Marla]);
    assert!(!g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Fireside));
    // She moves in the next morning.
    g.app.world_mut().resource_mut::<Blocks>().0.set(x + 3, y + 1, z, Block::Torch);
    g.steps(60);
    assert!(g.get::<Residents>().0.is_empty(), "not at night");
    set_hour(&mut g, 7.0);
    assert_eq!(g.get::<Residents>().0.iter().map(|r| r.who).collect::<Vec<_>>(), [Who::Marla]);
    assert!(g.get::<Tale>().quests.iter().any(|q| q.goal == Goal::Guest(Who::Marla) && q.done));
    assert_eq!(sitting(&mut g), []);
    // Her home is torn down: she looks for one again, and takes the next.
    g.app.world_mut().resource_mut::<Blocks>().0.set(x, y, z, Block::Air);
    g.steps(60);
    assert!(g.get::<Residents>().0[0].away);
    assert_eq!(g.get::<Tale>().story.active, Some(Goal::Guest(Who::Marla)));
    g.app.world_mut().resource_mut::<Blocks>().0.set(x, y, z, Block::BedHead);
    set_hour(&mut g, 7.0);
    assert!(!g.get::<Residents>().0[0].away && sitting(&mut g).is_empty());
    // With homes for all three they celebrate, wherever they live.
    for (i, who) in [Who::Bolko, Who::Nimm].into_iter().enumerate() {
        let far = bricks_world::residents::Resident::new(who, 0, [5000, 3, i as i32 * 900]);
        g.app.world_mut().resource_mut::<Residents>().0.push(far);
    }
    set_hour(&mut g, 18.5);
    assert_eq!(sitting(&mut g).len(), 3);
    assert_eq!(ask_at_the_fire(&mut g, Who::Nimm), Who::Nimm.person().party);
    let world = g.app.world_mut();
    assert_eq!(world.query::<&Neighbour>().iter(world).count(), 3, "nobody is at home");
    set_hour(&mut g, 7.0);
    assert_eq!(sitting(&mut g), []);
    set_hour(&mut g, 18.5);
    assert_eq!(sitting(&mut g), [], "not every evening");
}

/// Whether this one is there and sits on the bench already, and where.
fn guest(g: &mut Game, who: Who) -> Option<(bool, Vec3)> {
    let world = g.app.world_mut();
    let mut all = world.query::<(&Neighbour, &Transform)>();
    all.iter(world).find(|(n, _)| n.who == who).map(|(n, tf)| (n.sits() && n.ride.is_none(), tf.translation))
}

#[test]
fn everyone_arrives_in_an_own_way() {
    let mut g = Game::new("seed=731&time=12");
    let to_fire = |g: &Game, at: Vec3| {
        at.xz().distance(Vec3::from(g.get::<Blocks>().0.fireside().fire.map(|v| v as f32)).xz())
    };
    g.command("guest marla");
    g.steps(30);
    let (sits, at) = guest(&mut g, Who::Marla).expect("on the river");
    assert!(!sits && to_fire(&g, at) > 15.0, "{at}");
    assert_eq!(g.get::<Blocks>().0.block(at.x.floor() as i32, -1, at.z.floor() as i32), Some(Block::Water));
    g.steps(900);
    assert!(guest(&mut g, Who::Marla).unwrap().0);
    assert_eq!(g.get::<Tale>().story.arrived, Who::Marla.bit());
    // Bolko on foot, and back again on the way.
    g.command("guest bolko");
    g.steps(30);
    assert_eq!(sitting(&mut g), [Who::Bolko], "and Marla is gone");
    let mut far = vec![];
    while !guest(&mut g, Who::Bolko).unwrap().0 {
        let at = guest(&mut g, Who::Bolko).unwrap().1;
        far.push(to_fire(&g, at));
        assert!(far.len() < 200, "never arrives: {at}");
        g.steps(10);
    }
    assert!(far[0] > 12.0 && far.windows(2).any(|f| f[1] > f[0] + 0.4), "{far:?}");
    // Nimm only watches as long as somebody runs about without a light.
    g.command("guest nimm");
    g.steps(60);
    assert!(guest(&mut g, Who::Nimm).is_none());
    let eyes = |g: &Game| g.get::<crate::arrivals::Arrivals>().eyes.map(|e| e.0);
    let hidden = eyes(&g).expect("two eyes in the dark");
    let [x, y, z] = hidden.map(|v| v as f32);
    let back = g.feet();
    g.app.world_mut().resource_mut::<Player>().body.pos = [x + 0.5, y, z + 3.5];
    g.steps(30);
    assert!(eyes(&g).is_some_and(|c| c != hidden), "hides somewhere else");
    g.app.world_mut().resource_mut::<Player>().body.pos = back.to_array();
    let [x, y, z] = g.get::<Blocks>().0.fireside().fire;
    for dx in [1, -1] {
        g.app.world_mut().resource_mut::<Blocks>().0.set(x + dx, y, z + 1, Block::Torch);
    }
    g.steps(200);
    assert!(guest(&mut g, Who::Nimm).is_some() && eyes(&g).is_none(), "comes to the light");
    g.steps(900);
    assert!(guest(&mut g, Who::Nimm).unwrap().0);
    // Everybody at once, by command.
    g.command("guest party");
    g.steps(60);
    assert_eq!(sitting(&mut g).len(), 3);
    assert!(Who::ALL.into_iter().all(|w| guest(&mut g, w).unwrap().0));
}

#[test]
fn a_gamepad_plays_and_uses_the_menus() {
    use bevy::input::gamepad::*;
    let mut g = Game::new("time=12");
    g.command("give wood 9");
    let pad = g.app.world_mut().spawn_empty().id();
    let connection = GamepadConnection::Connected { name: "test".into(), vendor_id: None, product_id: None };
    g.app.world_mut().write_message(GamepadConnectionEvent::new(pad, connection));
    g.steps(2);
    let axis = |g: &mut Game, axis, value| {
        let event = RawGamepadAxisChangedEvent::new(pad, axis, value);
        g.app.world_mut().write_message(RawGamepadEvent::Axis(event));
    };
    let button = |g: &mut Game, button, steps| {
        for (value, steps) in [(1.0, steps), (0.0, 2)] {
            let event = RawGamepadButtonChangedEvent::new(pad, button, value);
            g.app.world_mut().write_message(RawGamepadEvent::Button(event));
            g.steps(steps);
        }
    };
    // A worn stick does not move anybody; walking, then running.
    let start = g.feet();
    axis(&mut g, GamepadAxis::LeftStickY, 0.12);
    assert_eq!(g.after(20), start);
    axis(&mut g, GamepadAxis::LeftStickY, 1.0);
    let walked = g.after(20).distance(start);
    assert!(walked > 1.0 && g.get::<Condition>().stamina.left == 100.0, "walks {walked}");
    button(&mut g, GamepadButton::LeftThumb, 1);
    g.steps(20);
    assert!(g.get::<Condition>().stamina.left < 100.0, "runs on without holding the button");
    axis(&mut g, GamepadAxis::LeftStickY, 0.0);
    let yaw = g.get::<Player>().yaw;
    axis(&mut g, GamepadAxis::RightStickX, 1.0);
    g.steps(10);
    axis(&mut g, GamepadAxis::RightStickX, 0.0);
    g.steps(2);
    assert!(g.get::<Player>().yaw < yaw - 0.5, "looks to the right");
    let chosen = |g: &Game| g.get::<Hotbar>().selected;
    button(&mut g, GamepadButton::RightTrigger, 1);
    button(&mut g, GamepadButton::DPadRight, 1);
    assert_eq!(chosen(&g), 2);
    button(&mut g, GamepadButton::LeftTrigger, 1);
    assert_eq!(chosen(&g), 1);
    // The bag: the cross goes to a slot, A takes what is there and puts it into the next one.
    button(&mut g, GamepadButton::North, 1);
    assert!(g.get::<Bag>().open);
    let slots = g.get::<Bag>().items.slots;
    let full = slots.iter().position(Option::is_some).expect("wood");
    let spot = |g: &mut Game, i: usize| {
        let name = format!("slot{i}");
        g.buttons().into_iter().find(|(n, _)| *n == name).expect("a slot").1 * SIZE
    };
    let goal = spot(&mut g, full);
    for _ in 0..40 {
        let d = goal - g.get::<crate::pad::Pad>().pointer();
        if d.length() < 2.0 {
            break;
        }
        let way = match d.x.abs() > d.y.abs() {
            true if d.x > 0.0 => GamepadButton::DPadRight,
            true => GamepadButton::DPadLeft,
            false if d.y > 0.0 => GamepadButton::DPadDown,
            false => GamepadButton::DPadUp,
        };
        button(&mut g, way, 1);
    }
    assert!(g.get::<crate::pad::Pad>().pointer().distance(goal) < 2.0, "the cross reaches every slot");
    button(&mut g, GamepadButton::South, 1);
    button(&mut g, GamepadButton::DPadRight, 1);
    button(&mut g, GamepadButton::South, 1);
    assert!(g.get::<Bag>().items.slots[full + 1] == slots[full], "moved to the next slot");
    let y = g.feet().y;
    button(&mut g, GamepadButton::East, 4);
    assert!(!g.get::<Bag>().open && g.feet().y == y);
    // Every menu opens and closes again; the pause, too.
    let paused = |g: &Game| g.get::<crate::pause::Pause>().0;
    button(&mut g, GamepadButton::Start, 1);
    assert!(paused(&g));
    button(&mut g, GamepadButton::East, 1);
    assert!(!paused(&g));
    button(&mut g, GamepadButton::DPadDown, 1);
    assert!(g.get::<crate::gfx::Graphics>().open);
    button(&mut g, GamepadButton::East, 1);
    assert!(!g.get::<crate::gfx::Graphics>().open && !paused(&g));
    button(&mut g, GamepadButton::Select, 1);
    assert!(g.get::<Tale>().open());
    button(&mut g, GamepadButton::East, 1);
    assert!(!g.get::<Tale>().open() && !paused(&g));
    // The triggers: looking down, the right one digs.
    axis(&mut g, GamepadAxis::RightStickY, -1.0);
    g.steps(40);
    axis(&mut g, GamepadAxis::RightStickY, 0.0);
    let changes = g.get::<Blocks>().0.changes;
    button(&mut g, GamepadButton::RightTrigger2, 150);
    assert!(g.get::<Blocks>().0.changes > changes, "digs");
}

#[test]
fn only_the_knife_hits_game_and_a_boar_hits_back() {
    let mut g = Game::new("time=12");
    let game = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Critter>().iter(world).filter(|c| c.0.is_prey()).count()
    };
    let beside = |g: &mut Game, steps: usize| {
        for _ in 0..steps {
            // It stands still in front of the player.
            let (me, yaw) = (g.feet(), g.get::<Player>().yaw);
            let at = me + Quat::from_rotation_y(yaw) * Vec3::new(0.0, 0.0, -1.8);
            let world = g.app.world_mut();
            for mut c in world.query::<&mut Critter>().iter_mut(world).filter(|c| c.0.is_prey()) {
                c.0.body.pos = at.to_array();
            }
            g.app.world_mut().resource_mut::<Player>().pitch = -0.7;
            g.steps(1);
        }
    };
    g.command("give stone_sword 1");
    g.command("spawn gaunt_stag");
    beside(&mut g, 3);
    g.touch(TouchPhase::Started, 0.5, 0.5);
    beside(&mut g, 20);
    g.touch(TouchPhase::Ended, 0.5, 0.5);
    assert_eq!((game(&mut g), g.count("raw_venison")), (1, 0), "not without the knife");
    g.command("give knife 1");
    g.touch(TouchPhase::Started, 0.5, 0.5);
    for _ in 0..200 {
        if game(&mut g) > 0 {
            beside(&mut g, 1);
        }
    }
    g.touch(TouchPhase::Ended, 0.5, 0.5);
    assert_eq!((game(&mut g), g.count("raw_venison")), (0, 2));
    g.command("spawn mire_boar");
    g.steps(5);
    {
        let world = g.app.world_mut();
        let mut all = world.query::<&mut Critter>();
        let mut boar = all.iter_mut(world).find(|c| c.0.is_prey()).unwrap();
        assert!(!boar.0.hurt(10.0));
    }
    g.steps(120);
    assert!(g.get::<Condition>().needs.life < 90.0, "{}", g.get::<Condition>().needs.life);
}

#[test]
fn korbin_below_gets_his_piece_of_meat() {
    let mut g = Game::new("seed=731&time=10&world=-1");
    let ask = |g: &mut Game| {
        if g.get::<Chat>().with.is_some() {
            g.press("bye");
        }
        g.app.world_mut().resource_mut::<Chat>().greet(Who::Hunter, &mut Default::default());
        g.steps(4);
        g.get::<Chat>().line.clone()
    };
    let has = |g: &Game, deed| g.get::<Tale>().story.has(deed);
    let there = |g: &mut Game| {
        let world = g.app.world_mut();
        world.query::<&Neighbour>().iter(world).any(|n| n.who == Who::Hunter)
    };
    let [x, y, z] = bricks_world::hunt::stands(731);
    g.command(&format!("teleport {x} {y} {}", z - 2.5));
    g.steps(90);
    assert!(!there(&mut g), "only a note");
    g.command("set hunt 0");
    g.steps(5);
    assert!(there(&mut g));
    assert_eq!(g.get::<Chat>().line, bricks_world::hunt::HELLO);
    ask(&mut g);
    assert_eq!((g.count("knife"), g.count("maggot"), has(&g, Deed::Knife)), (1, 3, true));
    assert_eq!(ask(&mut g), bricks_world::hunt::HARE_ASKED);
    g.press("bye");
    // Meat is roasted on the grill only, and makes strong.
    g.command("set hunt 3");
    g.command("give raw_hare 2");
    let make = |g: &mut Game, item: &str| {
        g.tip(KeyCode::KeyE);
        g.press(&format!("recipe:{item}"));
        g.press("craft");
        g.tip(KeyCode::KeyE);
        g.count(item)
    };
    assert_eq!(make(&mut g, "roast_hare"), 0);
    let [x, y, z] = g.feet().to_array().map(|v| v.floor() as i32);
    g.app.world_mut().resource_mut::<Blocks>().0.set(x, y + 1, z - 2, Block::Grill);
    assert_eq!((make(&mut g, "roast_hare"), make(&mut g, "roast_hare")), (1, 2));
    ask(&mut g);
    assert!(has(&g, Deed::Hare) && g.count("roast_hare") == 1);
    g.press("bye");
    let slot = g.get::<Bag>().items.slots.iter().position(|s| s.is_some_and(|(i, _)| i == Item::RoastHare));
    g.app.world_mut().resource_mut::<Hotbar>().selected = slot.unwrap();
    // Into the air, away from him.
    let mut me = g.app.world_mut().resource_mut::<Player>();
    (me.yaw, me.pitch) = (0.0, 1.2);
    g.steps(2);
    g.tap(0.5, 0.4);
    g.steps(2);
    assert!(g.get::<Condition>().needs.strong > 100.0 && g.count("roast_hare") == 0);
    g.command("world 0");
    g.steps(5);
    assert!(!there(&mut g));
}

#[test]
fn the_uneasy_see_shades_that_are_not_there() {
    use crate::dread::Phantom;
    use bricks_world::needs::Effect;
    let mut g = Game::new("time=12");
    let phantoms = |g: &mut Game| {
        let world = g.app.world_mut();
        world
            .query_filtered::<&Transform, With<Phantom>>()
            .iter(world)
            .map(|t| t.translation)
            .collect::<Vec<_>>()
    };
    g.command("set unease 99");
    g.steps(60);
    // At home a sunny day calms down.
    let unease = g.get::<Condition>().needs.unease;
    assert!(g.get::<Condition>().needs.effects() == [Effect::Uneasy] && unease < 97.0, "{unease}");
    g.command("world -1");
    g.steps(60);
    g.command("set unease 98");
    let before = g.get::<Condition>().needs.unease;
    let mut seen = vec![];
    for _ in 0..900 {
        g.steps(1);
        seen = phantoms(&mut g);
        if !seen.is_empty() {
            break;
        }
    }
    assert_eq!(seen.len(), 1, "at {}", g.feet());
    assert!(g.get::<Condition>().needs.unease > before, "it grows below, also by day");
    // Whoever turns to it sees nothing.
    let to = seen[0] - g.feet();
    assert!(to.length() > 9.0);
    g.app.world_mut().resource_mut::<Player>().yaw = (-to.x).atan2(-to.z);
    g.steps(45);
    assert!(phantoms(&mut g).is_empty() && g.get::<Condition>().needs.life == 100.0);
}

#[test]
fn trembling_hands_miss_and_victories_calm() {
    let mut g = Game::new("time=12");
    g.steps(60);
    g.command("give stone_sword 1");
    // How many of 20 blows at a golem that cannot die hit it, and how long a block takes.
    let hits = |g: &mut Game, unease: f32| {
        g.command("spawn golem");
        g.touch(TouchPhase::Started, 0.51, 0.55);
        let (mut blows, mut hits, mut before) = (0, 0, 9.0);
        for _ in 0..2000 {
            let mut condition = g.app.world_mut().resource_mut::<Condition>();
            (condition.needs.unease, condition.needs.life, condition.stamina.left) = (unease, 100.0, 100.0);
            let world = g.app.world_mut();
            for mut beast in world.query::<&mut Beast>().iter_mut(world) {
                hits += (beast.0.life < 1e6) as u32;
                beast.0.life = 1e6;
            }
            let swing = g.get::<Mining>().swing;
            blows += (swing < before) as u32;
            before = swing;
            if blows > 60 {
                break;
            }
            g.steps(1);
        }
        // The first one counts as one, since its life was set.
        (blows - 1, hits - 1)
    };
    let (blows, calm) = hits(&mut g, 0.0);
    assert!(blows == 60 && calm >= 57, "calm hands hit: {calm}");
    g.command("set unease 0");
    let world = g.app.world_mut();
    for mut beast in world.query::<&mut Beast>().iter_mut(world) {
        beast.0.life = 1.0;
    }
    g.app.world_mut().resource_mut::<Condition>().needs.unease = 70.0;
    for _ in 0..200 {
        if g.beasts() > 0 {
            g.steps(1);
        }
    }
    let after = g.get::<Condition>().needs.unease;
    assert!(g.beasts() == 0 && (45.0..52.0).contains(&after), "a victory calms: {after}");
    g.touch(TouchPhase::Ended, 0.51, 0.55);
    g.steps(30);
    let (_, afraid) = hits(&mut g, 100.0);
    assert!((30..50).contains(&afraid), "a third goes wrong: {afraid}");
}

#[test]
fn trembling_hands_dig_slower() {
    let digs = |unease: f32| {
        let mut g = Game::new("time=12");
        g.command("set mining 0.1");
        g.app.world_mut().resource_mut::<Player>().pitch = -1.3;
        g.steps(20);
        g.touch(TouchPhase::Started, 0.6, 0.5);
        for n in 0..3000 {
            if g.get::<Mining>().broken > 0 {
                return n as f32;
            }
            g.app.world_mut().resource_mut::<Condition>().needs.unease = unease;
            g.steps(1);
        }
        panic!("nothing was dug");
    };
    let more = digs(100.0) / digs(0.0);
    assert!((1.25..1.85).contains(&more), "a third of the strokes is lost: {more}");
}

#[test]
fn knut_lines_the_chest_above_and_below() {
    let mut g = Game::new("seed=731&time=10");
    let there = |g: &mut Game, who: Who| {
        let world = g.app.world_mut();
        world.query::<&Neighbour>().iter(world).any(|n| n.who == who)
    };
    let linings = |g: &Game| g.get::<Tale>().story.linings;
    let [x, y, z] = bricks_world::knut::stands(731, Who::Smuggler);
    g.command(&format!("teleport {x} {y} {}", z - 3.0));
    g.steps(90);
    assert!(!there(&mut g, Who::Smuggler), "only after a journey");
    // The ship keeps the player out: first along the wall, then into it.
    let keel = Site::Keel.place(731).map(|v| v as f32);
    g.command(&format!("teleport {} {y} {}", keel[0] - 2.5, keel[2] - 5.0));
    g.app.world_mut().resource_mut::<Player>().yaw = std::f32::consts::PI;
    g.hold(KeyCode::KeyW, 90);
    assert!(g.feet().z < keel[2] - 1.0, "{}", g.feet());
    g.command("set story 6");
    g.app.world_mut().resource_mut::<Tale>().story.met = 0;
    g.command(&format!("teleport {x} {y} {}", z - 3.0));
    g.steps(8);
    assert!(there(&mut g, Who::Smuggler));
    assert_eq!(g.get::<Chat>().line, bricks_world::knut::HELLO[0]);
    g.command("give cherry_wood 8");
    g.press("more");
    assert_eq!((g.count("cherry_wood"), linings(&g)), (0, 1));
    g.press("more");
    assert_eq!(g.get::<Chat>().line, bricks_world::knut::LININGS[1].asked);
    g.press("bye");

    g.command("world -1");
    let [x, y, z] = bricks_world::knut::stands(731, Who::Pirate);
    g.command(&format!("teleport {x} {y} {}", z - 1.5));
    g.steps(90);
    assert!(there(&mut g, Who::Pirate) && !there(&mut g, Who::Smuggler));
    assert_eq!(g.get::<Chat>().line, bricks_world::knut::HELLO[1]);
    g.command("give tough_root 6");
    g.press("more");
    assert_eq!((g.count("tough_root"), linings(&g)), (0, 9));
    g.press("bye");
    g.command("world 0");
    g.steps(5);
    assert!(!there(&mut g, Who::Pirate));
}

#[test]
fn perf_shows_where_the_time_goes_until_it_is_ended() {
    use crate::perf::Table;
    let mut g = Game::new("time=12");
    let table = |g: &mut Game| {
        let world = g.app.world_mut();
        let (children, seen) =
            world.query_filtered::<(&Children, &Visibility), With<Table>>().single(world).unwrap();
        let (now, seen) = (children[1], *seen != Visibility::Hidden);
        (seen, world.get::<Text>(now).unwrap().0.clone())
    };
    assert!(!table(&mut g).0);
    g.command("perf");
    // It counts real seconds.
    let begin = std::time::Instant::now();
    while table(&mut g).1.is_empty() && begin.elapsed().as_secs() < 20 {
        g.steps(5);
    }
    let (seen, text) = table(&mut g);
    let numbers: Vec<f32> = text.lines().skip(1).map(|l| l.parse().unwrap()).collect();
    let [frame, _, wait, input, game, _, after, ..] = numbers[..] else { panic!("{text}") };
    assert!(seen && game > 0.0 && (wait + input + game + after - frame).abs() < 0.2 * frame + 0.5, "{text}");
    g.command("perf");
    assert!(!table(&mut g).0);
}
