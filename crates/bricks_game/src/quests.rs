//! The story in the game: bottles that float at the bank, letters to read, and the list of tasks
//! (`guide.rs` shows the way). What happens when is decided in `bricks_world::story`.

use bevy::prelude::*;
use bevy::text::FontWeight;
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::Story;
use bricks_world::sound::Sound;
use bricks_world::story::{Deed, Goal, LETTERS, Quest, bottle_place, text};

use crate::boat::Ship;
use crate::config::Settings;
use crate::console::Console;
use crate::player::{Mode, Player};
use crate::save::Loaded;
use crate::shapes::{self, Wood};
use crate::sound::Sounds;
use crate::style::{DIM, GOLD, INK, Icon, Style, TEXT, panel, pill, text as label};
use crate::testhook::SimClock;
use crate::ui::{Clickable, UiClick, capture, release};
use crate::voice::Voice;
use crate::world::Blocks;

/// A bottle is fished out, and a place counts as visited, from this far away.
const REACH: f32 = 3.5;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Letter(usize),
    List,
}

#[derive(Resource, Default)]
pub struct Tale {
    pub story: Story,
    /// What the player did in this frame.
    pub deeds: Vec<Deed>,
    pub quests: Vec<Quest>,
    /// Title of the task that the marker shows; otherwise the first.
    chosen: String,
    page: Option<Page>,
    recapture: bool,
}

impl Tale {
    pub fn open(&self) -> bool {
        self.page.is_some()
    }

    pub fn quest(&self) -> Option<&Quest> {
        self.quests.iter().find(|q| q.title == self.chosen).or(self.quests.first())
    }

    fn turn_to(&mut self, page: Option<Page>, cursor: &mut CursorOptions) {
        if page.is_some() && self.page.is_none() {
            self.recapture = release(cursor);
        } else if page.is_none() && self.recapture {
            capture(cursor);
        }
        self.page = page;
    }
}

#[derive(Component)]
struct Bottle;
#[derive(Component)]
struct Paper;
#[derive(Component, Clone, Copy)]
pub enum Button {
    List,
    Letter(usize),
    Quest(usize),
    Close,
}

pub struct QuestsPlugin;

impl Plugin for QuestsPlugin {
    fn build(&self, app: &mut App) {
        let story = app.world().resource::<Loaded>().0.story.unwrap_or_default();
        app.insert_resource(Tale { story, ..default() })
            .add_systems(Startup, spawn)
            .add_systems(Update, (tell, float, pages, unroll).chain().after(crate::player::move_player));
    }
}

fn spawn(mut commands: Commands, wood: Res<Wood>, mut meshes: ResMut<Assets<Mesh>>) {
    commands.spawn((
        Mesh3d(meshes.add(shapes::bottle())),
        MeshMaterial3d(wood.0.clone()),
        Transform::default(),
        Visibility::Hidden,
        Bottle,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.02, 0.03, 0.05, 0.4)),
        GlobalZIndex(7),
        Visibility::Hidden,
        Clickable,
        Paper,
    ));
}

/// Finds bottles and places, and notices finished tasks.
fn tell(
    clock: Res<SimClock>,
    settings: Res<Settings>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    ship: Res<Ship>,
    mut tale: ResMut<Tale>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut known: Local<Option<Story>>,
) {
    let tale = &mut *tale;
    let world = blocks.0.generator.world;
    if player.mode == Mode::Boat && ship.boat.is_some_and(|b| b.speed.abs() > 1.0) {
        tale.deeds.push(Deed::Rowed);
    }
    if world != 0 {
        tale.deeds.push(Deed::Entered(world));
    }
    for deed in std::mem::take(&mut tale.deeds) {
        if tale.story.deed(deed) {
            sounds.play(Sound::LevelUp);
            let next = tale.story.bottle().is_some();
            let more = if next { "Am Ufer glitzert etwas." } else { "Fortsetzung folgt." };
            console.say(format!("Aufgabe geschafft! {more}"));
        }
    }
    if clock.dt > 0.0 && world == 0 && player.mode != Mode::Fly && !settings.orbit_view {
        let [x, _, z] = player.body.pos;
        let near = |[px, pz]: [f32; 2]| (px - x).hypot(pz - z) < REACH;
        // The places are known from the last frame.
        if *known == Some(tale.story) {
            for quest in tale.quests.iter().filter(|q| q.place.is_some_and(near)) {
                match quest.goal {
                    Goal::Bottle => {
                        let n = tale.story.found;
                        tale.story.found += 1;
                        sounds.play(Sound::Pick);
                        // Reading stops the mouse from turning the view.
                        tale.recapture |= tale.page.is_none() && release(&mut cursor);
                        tale.page = Some(Page::Letter(n));
                    }
                    Goal::House => {
                        tale.story.visited = true;
                        console.say("Hier hat jemand gewohnt. Das Bett ist noch gemacht.".into());
                    }
                    // He speaks for himself.
                    Goal::Ferryman | Goal::Task => {}
                }
            }
        }
    }
    if *known != Some(tale.story) {
        *known = Some(tale.story);
        // The places are the same in all worlds, but the ground is that of home.
        let home = bricks_world::Generator::new(blocks.0.generator.seed, 0);
        tale.quests = tale.story.quests(&home);
    }
}

fn float(
    clock: Res<SimClock>,
    blocks: Res<Blocks>,
    tale: Res<Tale>,
    bottle: Single<(&mut Transform, &mut Visibility), With<Bottle>>,
    mut place: Local<Option<(usize, [f32; 2])>>,
) {
    let (mut tf, mut visible) = bottle.into_inner();
    let Some(n) = tale.story.bottle().filter(|_| blocks.0.generator.world == 0) else {
        visible.set_if_neq(Visibility::Hidden);
        return;
    };
    if place.is_none_or(|(i, _)| i != n) {
        *place = Some((n, bottle_place(&blocks.0.generator, n)));
    }
    let Some((_, [x, z])) = *place else { return };
    let t = clock.seconds;
    visible.set_if_neq(Visibility::Inherited);
    tf.translation = Vec3::new(x, 0.02 + 0.03 * (t * 1.9).sin(), z);
    // Leans and slowly turns.
    tf.rotation = Quat::from_rotation_y(t * 0.25) * Quat::from_rotation_z(0.9 + 0.15 * (t * 1.4).sin());
}

fn pages(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    buttons: Query<&Button>,
    style: Res<Style>,
    settings: Res<Settings>,
    paper: Single<(Entity, &mut Visibility), With<Paper>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    mut tale: ResMut<Tale>,
    mut voice: ResMut<Voice>,
    mut shown: Local<Option<(Page, String)>>,
) {
    let pressed = click.0.and_then(|e| buttons.get(e).ok().copied());
    let close = keys.just_pressed(KeyCode::Escape) && tale.open();
    if close || matches!(pressed, Some(Button::Close)) {
        tale.turn_to(None, &mut cursor);
    } else if keys.just_pressed(KeyCode::KeyJ) || matches!(pressed, Some(Button::List)) {
        let page = if tale.open() { None } else { Some(Page::List) };
        tale.turn_to(page, &mut cursor);
    } else if let Some(Button::Letter(n)) = pressed {
        tale.turn_to(Some(Page::Letter(n)), &mut cursor);
    } else if let Some(Button::Quest(i)) = pressed {
        tale.chosen = tale.quests.get(i).map(|q| q.title.clone()).unwrap_or_default();
    }
    let now = tale.page.map(|p| (p, tale.quest().map(|q| q.title.clone()).unwrap_or_default()));
    if *shown == now {
        return;
    }
    // Letters are read aloud until they are closed.
    match now.as_ref().map(|(p, _)| *p) {
        page if page == shown.as_ref().map(|(p, _)| *p) => {}
        Some(Page::Letter(n)) => voice.say(LETTERS[n].id),
        _ => voice.hush(),
    }
    let (paper, mut visible) = paper.into_inner();
    *visible = if now.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    commands.entity(paper).despawn_children().with_children(|root| match tale.page {
        Some(Page::Letter(n)) => draw_letter(root, n, &style, settings.test),
        Some(Page::List) => draw_list(root, &tale),
        None => {}
    });
    *shown = now;
}

/// The letter unrolls when it is opened.
#[derive(Component)]
struct Unroll(f32);

fn unroll(clock: Res<SimClock>, mut letters: Query<(&mut Unroll, &mut UiTransform)>) {
    for (mut open, mut tf) in &mut letters {
        if open.0 < 1.0 {
            open.0 = (open.0 + clock.dt / 0.35).min(1.0);
            tf.scale = Vec2::new(1.0, 1.0 - 0.85 * (1.0 - open.0).powi(3));
        }
    }
}

fn draw_letter(root: &mut ChildSpawnerCommands, n: usize, style: &Style, test: bool) {
    let letter = &LETTERS[n];
    let ink = Color::srgb(0.17, 0.09, 0.05);
    let written = |text: String, size: f32, color: Color| {
        let font = TextFont {
            font: style.hand.clone().into(),
            weight: FontWeight(600),
            ..TextFont::from_font_size(size)
        };
        (Text::new(text), font, TextColor(color))
    };
    root.spawn((
        Node {
            width: Val::Vw(78.0),
            max_width: Val::Px(760.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(5.0),
            padding: UiRect::axes(Val::Px(62.0), Val::Px(38.0)),
            ..default()
        },
        style.icon(Icon::Parchment, false),
        // Pictures of the tests show it open at once.
        Unroll(if test { 1.0 } else { 0.0 }),
        // A tap anywhere on it closes it.
        Clickable,
        Button::Close,
    ))
    .with_children(|p| {
        p.spawn(written(letter.title.into(), 30.0, ink));
        p.spawn(written(text(letter.id), 22.0, ink));
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|line| {
            line.spawn(written(format!("Aufgabe: {}", letter.task), 22.0, Color::srgb(0.5, 0.1, 0.06)));
            let size = Val::Px(54.0);
            line.spawn((
                Node { width: size, height: size, flex_shrink: 0.0, ..default() },
                style.icon(Icon::Wax, false),
                Clickable,
                Name::new("close"),
                Button::Close,
            ));
        });
    });
}

fn draw_list(root: &mut ChildSpawnerCommands, tale: &Tale) {
    let button = |p: &mut ChildSpawnerCommands, text: &str, name: String, chosen: bool, action: Button| {
        let mut b = p.spawn((pill(false), Name::new(name), action));
        if chosen {
            b.insert((BorderColor::all(GOLD), BackgroundColor(GOLD.with_alpha(0.14))));
        }
        b.with_children(|b| {
            b.spawn(label(text, 15.0, if chosen { GOLD } else { TEXT }));
        });
    };
    let sheet = Node {
        width: Val::Vw(66.0),
        max_width: Val::Px(620.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(8.0),
        padding: UiRect::all(Val::Px(18.0)),
        ..default()
    };
    root.spawn(panel(sheet)).with_children(|p| {
        p.spawn(label("Aufgaben", 20.0, TEXT));
        for (i, quest) in tale.quests.iter().enumerate() {
            button(p, &quest.title, format!("quest{i}"), tale.quest() == Some(quest), Button::Quest(i));
        }
        if tale.quests.is_empty() {
            p.spawn(label("Alles erledigt. Fortsetzung folgt.", 14.0, DIM));
        }
        if tale.story.found > 0 {
            p.spawn(label("Briefe von Fiete Kiesel", 15.0, DIM));
        }
        let gap = Val::Px(6.0);
        p.spawn(Node { flex_wrap: FlexWrap::Wrap, column_gap: gap, row_gap: gap, ..default() })
            .with_children(|row| {
                for (n, letter) in LETTERS.iter().enumerate().take(tale.story.found) {
                    button(row, letter.title, format!("letter{n}"), false, Button::Letter(n));
                }
            });
        p.spawn((pill(true), Name::new("close"), Button::Close)).with_children(|b| {
            b.spawn(label("Fertig", 15.0, INK));
        });
    });
}
