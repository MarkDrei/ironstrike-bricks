//! "Meine Welten", opened from the pause screen: choose a saved world, name it, begin a new one.

use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::prelude::*;

use crate::save::{self, Entry, SaveState};
use crate::style::{ACCENT, DIM, FIELD, INK, TEXT, panel, pill, text};
use crate::ui::{Clickable, UiClick};

/// Worlds that fit on a phone at once.
const ROWS: usize = 4;
const LONGEST: usize = 28;

#[derive(Resource, Default)]
pub struct Worlds {
    pub open: bool,
    list: Vec<Entry>,
    /// First of the list that is shown.
    first: usize,
    /// The name being typed, for a new world or the one in this slot.
    typing: Option<(Option<String>, String)>,
}

impl Worlds {
    pub fn typing(&self) -> bool {
        self.typing.is_some()
    }
}

#[derive(Component, Clone, Copy)]
pub enum Action {
    Open,
    Close,
    Play(usize),
    Rename(usize),
    New,
    More,
    Done,
}

#[derive(Component)]
struct Root;

pub struct WorldsPlugin;

impl Plugin for WorldsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Worlds>()
            .add_systems(Startup, spawn)
            .add_systems(
                PreUpdate,
                // The console must not see what is typed here, and the pause no keys at all.
                read_keys.after(crate::console::read_keys).before(crate::ui::ui_click),
            )
            .add_systems(Update, (act, draw.run_if(resource_changed::<Worlds>)).chain());
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.6)),
        GlobalZIndex(9),
        Visibility::Hidden,
        // Next to the list; that must not end the pause as well.
        Clickable,
        Action::Close,
        Root,
    ));
}

fn read_keys(
    mut events: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut worlds: ResMut<Worlds>,
    mut state: ResMut<SaveState>,
) {
    if !worlds.open {
        events.clear();
        return;
    }
    for event in events.read().filter(|e| e.state.is_pressed()) {
        let worlds = &mut *worlds;
        let Some((_, name)) = &mut worlds.typing else {
            worlds.open &= event.logical_key != Key::Escape;
            continue;
        };
        match &event.logical_key {
            Key::Enter => finish(worlds, &mut state),
            Key::Escape => worlds.typing = None,
            Key::Backspace => {
                name.pop();
            }
            _ => {
                name.extend(event.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control()));
                *name = name.chars().take(LONGEST).collect();
            }
        }
    }
    keys.reset_all();
}

/// Asks for a name. The browser has a field of its own, which also brings up the keyboard of a phone.
fn ask(worlds: &mut Worlds, state: &mut SaveState, slot: Option<String>, name: String) {
    #[cfg(target_arch = "wasm32")]
    {
        let answer = web_sys::window()
            .and_then(|w| w.prompt_with_message_and_default("Name der Welt", &name).ok().flatten());
        if let Some(name) = answer {
            worlds.typing = Some((slot, name));
            finish(worlds, state);
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = state;
        worlds.typing = Some((slot, name));
    }
}

/// Takes the typed name. Without one the field stays open.
fn finish(worlds: &mut Worlds, state: &mut SaveState) {
    let Some((slot, name)) = worlds.typing.take() else { return };
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(LONGEST).collect();
    match slot {
        _ if name.is_empty() => {}
        Some(slot) => save::rename(state, &slot, &name),
        None => {
            save::create(state, None, name);
        }
    }
    worlds.list = save::worlds();
}

fn act(
    click: Res<UiClick>,
    actions: Query<&Action>,
    mut worlds: ResMut<Worlds>,
    mut state: ResMut<SaveState>,
) {
    let Some(&action) = click.0.and_then(|e| actions.get(e).ok()) else { return };
    let worlds = &mut *worlds;
    match action {
        Action::Open => {
            *worlds = Worlds { open: true, list: save::worlds(), ..default() };
        }
        Action::Close if worlds.typing() => worlds.typing = None,
        Action::Close => worlds.open = false,
        Action::Play(i) => state.switch = worlds.list.get(i).map(|e| e.slot.clone()),
        Action::Rename(i) => {
            let Some(entry) = worlds.list.get(i) else { return };
            let (slot, name) = (entry.slot.clone(), entry.name.clone());
            ask(worlds, &mut state, Some(slot), name);
        }
        Action::New => {
            let name = format!("Welt {}", worlds.list.len() + 1);
            ask(worlds, &mut state, None, name);
        }
        Action::More => {
            worlds.first = if worlds.first + ROWS < worlds.list.len() { worlds.first + ROWS } else { 0 };
        }
        Action::Done => finish(worlds, &mut state),
    }
}

fn draw(
    mut commands: Commands,
    worlds: Res<Worlds>,
    state: Res<SaveState>,
    root: Single<(Entity, &mut Visibility), With<Root>>,
) {
    let (root, mut visible) = root.into_inner();
    *visible = if worlds.open { Visibility::Inherited } else { Visibility::Hidden };
    let mut root = commands.entity(root);
    root.despawn_children();
    if !worlds.open {
        return;
    }
    let button = |p: &mut ChildSpawnerCommands, label: &str, bright: bool, name: String, action: Action| {
        p.spawn((pill(bright), Name::new(name), action)).with_children(|b| {
            b.spawn(text(label, 15.0, if bright { INK } else { TEXT }));
        });
    };
    let row = || Node {
        column_gap: Val::Px(8.0),
        align_items: AlignItems::Center,
        padding: UiRect::axes(Val::Px(14.0), Val::Px(7.0)),
        border_radius: BorderRadius::all(Val::Px(10.0)),
        ..default()
    };
    let sheet = Node {
        width: Val::Vw(80.0),
        max_width: Val::Px(600.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(7.0),
        padding: UiRect::all(Val::Px(18.0)),
        ..default()
    };
    root.with_children(|root| {
        root.spawn((panel(sheet), Clickable)).with_children(|p| {
            if let Some((slot, name)) = &worlds.typing {
                let title =
                    if slot.is_some() { "Welt umbenennen" } else { "Wie soll die neue Welt heißen?" };
                p.spawn(text(title, 20.0, TEXT));
                p.spawn((row(), BackgroundColor(FIELD))).with_children(|r| {
                    r.spawn(text(format!("{name}|"), 20.0, ACCENT));
                });
                p.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                    let label = if slot.is_some() { "Speichern" } else { "Los geht's" };
                    button(r, label, true, "done".into(), Action::Done);
                    button(r, "Abbrechen", false, "close".into(), Action::Close);
                });
                return;
            }
            p.spawn(text("Meine Welten", 20.0, TEXT));
            for (i, entry) in worlds.list.iter().enumerate().skip(worlds.first).take(ROWS) {
                let here = entry.slot == state.slot;
                p.spawn((row(), BackgroundColor(FIELD))).with_children(|r| {
                    let words = Node { flex_direction: FlexDirection::Column, flex_grow: 1.0, ..default() };
                    r.spawn(words).with_children(|w| {
                        w.spawn(text(&entry.name, 17.0, if here { ACCENT } else { TEXT }));
                        let when = if here { "hier spielst du gerade".into() } else { entry.when() };
                        w.spawn(text(format!("{when}  ·  Seed {}", entry.seed), 12.0, DIM));
                    });
                    button(r, "Umbenennen", false, format!("rename:{}", entry.slot), Action::Rename(i));
                    if !here {
                        button(r, "Spielen", true, format!("play:{}", entry.slot), Action::Play(i));
                    }
                });
            }
            p.spawn(Node { column_gap: Val::Px(8.0), ..default() }).with_children(|r| {
                button(r, "Neue Welt", true, "new".into(), Action::New);
                if worlds.list.len() > ROWS {
                    button(r, "Weitere", false, "more".into(), Action::More);
                }
                button(r, "Zurück", false, "close".into(), Action::Close);
            });
        });
    });
}
