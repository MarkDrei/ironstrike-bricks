//! The story in the game: bottles that float at the bank, letters to read, and the log book
//! of quests (`guide.rs` shows the way to the active one). What happens when is decided in `bricks_world::story`.

use bevy::prelude::*;
use bevy::text::{FontWeight, Strikethrough};
use bevy::window::{CursorOptions, PrimaryWindow};
use bricks_world::Story;
use bricks_world::camp::CAMP_WORLD;
use bricks_world::sound::Sound;
use bricks_world::story::{CHAPTERS, Deed, Goal, LETTERS, Quest, bottle_place, text};
use bricks_world::wreck::DEEP;

use crate::boat::Ship;
use crate::config::Settings;
use crate::console::Console;
use crate::inventory::Bag;
use crate::player::{Mode, Player};
use crate::save::Loaded;
use crate::shapes::{self, Wood};
use crate::sound::Sounds;
use crate::style::{GOLD, Icon, Style};
use crate::testhook::SimClock;
use crate::ui::{Clickable, UiClick, capture, release};
use crate::voice::Voice;
use crate::world::Blocks;

/// A bottle is fished out, and a place counts as visited, from this far away.
const REACH: f32 = 3.5;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Letter(usize),
    /// The log book, with only the quests that are done or with all.
    Book(bool),
}

#[derive(Resource, Default)]
pub struct Tale {
    pub story: Story,
    /// What the player did in this frame.
    pub deeds: Vec<Deed>,
    pub quests: Vec<Quest>,
    /// The quest on the right page of the log book.
    picked: Option<Goal>,
    page: Option<Page>,
    /// The part of a long list in the log book; at first the one with the picked quest.
    leaf: Option<usize>,
    /// The letter was opened from the log book and leads back there.
    from_book: bool,
    /// Something in the log book was not seen yet.
    fresh: bool,
    /// What was active before the way to the start.
    before: Option<Goal>,
    /// The ferryman's words are on the screen.
    pub speaking: bool,
    recapture: bool,
}

impl Tale {
    pub fn open(&self) -> bool {
        self.page.is_some()
    }

    /// The active one.
    pub fn quest(&self) -> Option<&Quest> {
        self.quests.iter().find(|q| !q.done && Some(q.goal) == self.story.active)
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
enum Button {
    Book,
    Letter(usize),
    Quest(Goal),
    /// Show the way there, or stop that.
    Follow(Goal),
    Done(bool),
    Leaf(usize),
    Close,
}

/// On the button of the log book while there is something new.
#[derive(Component)]
struct Dot;

pub struct QuestsPlugin;

impl Plugin for QuestsPlugin {
    fn build(&self, app: &mut App) {
        let story = app.world().resource::<Loaded>().0.story.unwrap_or_default();
        app.insert_resource(Tale { story, ..default() })
            .add_systems(Startup, spawn)
            .add_systems(Update, (tell, float, pages, unroll).chain().after(crate::player::move_player));
    }
}

fn spawn(mut commands: Commands, wood: Res<Wood>, style: Res<Style>, mut meshes: ResMut<Assets<Mesh>>) {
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
        // Next to the page.
        Button::Close,
        Paper,
    ));
    commands.spawn((style.corner(5, Icon::Log), Name::new("quests"), Button::Book)).with_children(|b| {
        let dot = Node {
            position_type: PositionType::Absolute,
            right: Val::Px(1.0),
            top: Val::Px(1.0),
            width: Val::Px(9.0),
            height: Val::Px(9.0),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        b.spawn((dot, BackgroundColor(GOLD), Visibility::Hidden, Dot));
    });
}

/// Finds bottles and places, and notices finished tasks.
pub fn tell(
    clock: Res<SimClock>,
    settings: Res<Settings>,
    player: Res<Player>,
    blocks: Res<Blocks>,
    ship: Res<Ship>,
    mut tale: ResMut<Tale>,
    mut console: ResMut<Console>,
    mut sounds: ResMut<Sounds>,
    mut bag: ResMut<Bag>,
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
    let mut news = Vec::new();
    for deed in std::mem::take(&mut tale.deeds) {
        if let Some(n) = tale.story.deed(deed) {
            news.push(format!("Geschafft: {}.", LETTERS[n].name()));
        }
        for side in tale.story.side_deed(deed) {
            news.push(format!("Geschafft: {}.", side.title));
            if let Some((item, n)) = side.reward {
                let fits = bag.items.add(item, n) == 0;
                let words = if fits { "Dafür gibt es" } else { "Deine Tasche ist voll für" };
                news.push(format!("{words} {n} x {}.", item.name()));
            }
        }
    }
    if !news.is_empty() {
        sounds.play(Sound::LevelUp);
    }
    // What the ferryman hands over is read when he has finished speaking.
    let mut letter = tale.story.handed().filter(|_| !tale.speaking && !tale.open());
    if clock.dt > 0.0 && player.mode != Mode::Fly && !settings.orbit_view {
        let [x, _, z] = player.body.pos;
        let near = |[px, pz]: [f32; 2]| (px - x).hypot(pz - z) < REACH;
        // The places are known from the last frame.
        if *known == Some(tale.story) {
            for quest in
                tale.quests.iter().filter(|q| !q.done && q.world == world && q.place.is_some_and(near))
            {
                match quest.goal {
                    Goal::Bottle => letter = tale.story.bottle(),
                    Goal::House => {
                        // The place counts, whatever became of the house; the narrator says the rest.
                        tale.story.visited = true;
                    }
                    Goal::Task(_) if world == CAMP_WORLD => tale.deeds.push(Deed::Camped),
                    Goal::Task(_) => {}
                    Goal::Find(n) => {
                        let deep = n >= DEEP.first;
                        let (state, first) = if deep {
                            (&mut tale.story.deep.found, DEEP.first)
                        } else {
                            (&mut tale.story.wreck.found, 0)
                        };
                        *state = n + 1 - first;
                        sounds.play(Sound::Pick);
                        let marla = if deep { "Bring es der anderen Marla." } else { "Marla wird staunen." };
                        news.push(format!("Gefunden: {}. {marla}", quest.title));
                    }
                    Goal::Key => {
                        if !tale.story.key {
                            tale.story.key = true;
                            sounds.play(Sound::Pick);
                            news.push(
                                "Gefunden: der Aufziehschlüssel. Er gehört dem Mann, der stillsteht.".into(),
                            );
                        }
                    }
                    Goal::Start => {
                        if tale.story.active == Some(Goal::Start) {
                            let next = || tale.quests.iter().find(|q| q.leads()).map(|q| q.goal);
                            tale.story.active = tale.before.take().or_else(next);
                            news.push("Du bist wieder am Start.".into());
                        }
                    }
                    // He speaks for himself.
                    Goal::Ferryman
                    | Goal::Debt
                    | Goal::Glass
                    | Goal::Side(_)
                    | Goal::Guest(_)
                    | Goal::Fireside
                    | Goal::Sky
                    | Goal::Siblings
                    | Goal::Seal(_)
                    | Goal::Gate
                    | Goal::Mine
                    | Goal::Board
                    | Goal::Descent
                    | Goal::Deep
                    | Goal::Confess
                    | Goal::Show
                    | Goal::Lamp
                    | Goal::Cave
                    | Goal::Hammer
                    | Goal::Vaults
                    | Goal::Sign
                    | Goal::Song => {}
                }
            }
        }
    }
    if let Some(n) = letter {
        tale.story.find(n);
        sounds.play(Sound::Pick);
        // Reading stops the mouse from turning the view.
        tale.recapture |= tale.page.is_none() && release(&mut cursor);
        tale.page = Some(Page::Letter(n));
    }
    if *known != Some(tale.story) {
        let reach = tale.story.reach();
        if let Some([low, high]) = known.map(|k| k.reach()) {
            if reach[1] > high {
                news.push(match reach[1] {
                    1 => "In deiner Bootslaterne brennt eine ruhige Flamme: Welt +1 ist offen.".into(),
                    3 => "Klares Glas in deiner Bootslaterne: Welt +2 und +3 sind offen.".into(),
                    4 => "In deiner Bootslaterne brennt eine Glutflamme: Welt +4 ist offen.".into(),
                    _ => "Marlas Linse steckt in deiner Bootslaterne: Welt +5 bis +7 sind offen.".into(),
                });
            }
            if reach[0] < low {
                news.push(match reach[0] {
                    -1 => "Blaues Licht in deiner Bootslaterne: Welt -1 ist offen.".into(),
                    -2 => "In deiner Bootslaterne brennt eine dunkle Flamme: Welt -2 ist offen.".into(),
                    -3 => "Lumms Stirnlampe steckt in deiner Bootslaterne: Welt -3 ist offen.".into(),
                    _ => "Fenns Zeichen leuchtet auf deiner Bootslaterne: Welt -4 ist offen.".into(),
                });
            }
        }
        // The places are the same in all worlds, but the ground is that of home.
        let home = bricks_world::Generator::new(blocks.0.generator.seed, 0);
        let mut quests = tale.story.quests(&home);
        quests.push(Quest::start(&home));
        // New ones of the main story are active at once, others wait in the log book.
        let old = std::mem::replace(&mut tale.quests, quests);
        let mut new: Vec<_> = tale
            .quests
            .iter()
            .filter(|q| !q.done && !old.iter().any(|o| !o.done && o.goal == q.goal))
            .collect();
        new.sort_by_key(|q| !q.leads());
        if let Some(quest) = new.first().filter(|_| known.is_some()) {
            tale.fresh = true;
            let what = if quest.leads() { "Neue Aufgabe" } else { "Neu im Logbuch" };
            news.push(format!("{what}: {}", quest.title));
            if quest.leads() {
                tale.story.active = Some(quest.goal);
            }
        }
        // Done: on with another one, unless the player wanted none.
        if tale.story.active.is_some() && tale.quest().is_none() {
            tale.story.active = tale.quests.iter().find(|q| q.leads()).map(|q| q.goal);
        }
        *known = Some(tale.story);
    }
    if !news.is_empty() {
        console.say(news.join(" "));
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
    window: Single<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
    mut tale: ResMut<Tale>,
    mut voice: ResMut<Voice>,
    mut dot: Single<&mut Visibility, (With<Dot>, Without<Paper>)>,
    mut shown: Local<Option<(Page, [Option<Goal>; 2], Option<usize>)>>,
) {
    let (window, mut cursor) = window.into_inner();
    let pressed = click.0.and_then(|e| buttons.get(e).ok().copied());
    let close = keys.just_pressed(KeyCode::Escape) && tale.open();
    if close || matches!(pressed, Some(Button::Close)) {
        let back = matches!(tale.page, Some(Page::Letter(_))) && tale.from_book;
        tale.turn_to(back.then_some(Page::Book(false)), &mut cursor);
    } else if keys.just_pressed(KeyCode::KeyJ) || matches!(pressed, Some(Button::Book)) {
        let page = if tale.open() { None } else { Some(Page::Book(false)) };
        let open = |q: &&Quest| !q.done;
        tale.picked = tale.story.active.or(tale.quests.iter().find(open).map(|q| q.goal));
        tale.fresh = false;
        tale.leaf = None;
        tale.turn_to(page, &mut cursor);
    }
    match pressed {
        Some(Button::Letter(n)) => tale.turn_to(Some(Page::Letter(n)), &mut cursor),
        Some(Button::Quest(goal)) => tale.picked = Some(goal),
        Some(Button::Follow(goal)) => {
            let on = tale.story.active == Some(goal);
            tale.story.active = match (goal, on) {
                (Goal::Start, true) => tale.before.take(),
                (Goal::Start, false) => {
                    tale.before = tale.story.active;
                    Some(goal)
                }
                _ => (!on).then_some(goal),
            };
        }
        Some(Button::Done(only)) => (tale.page, tale.leaf) = (Some(Page::Book(only)), None),
        Some(Button::Leaf(n)) => tale.leaf = Some(n),
        _ => {}
    }
    // A letter that was just fished out does not belong to the book.
    tale.from_book = match tale.page {
        Some(Page::Book(_)) => true,
        Some(Page::Letter(_)) => tale.from_book,
        None => false,
    };
    dot.set_if_neq(if tale.fresh { Visibility::Inherited } else { Visibility::Hidden });
    let now = tale.page.map(|p| (p, [tale.picked, tale.story.active], tale.leaf));
    if *shown == now {
        return;
    }
    // Letters are read aloud until they are closed.
    match now.as_ref().map(|(p, ..)| *p) {
        page if page == shown.as_ref().map(|(p, ..)| *p) => {}
        Some(Page::Letter(n)) => voice.say(LETTERS[n].id),
        _ => voice.hush(),
    }
    let (paper, mut visible) = paper.into_inner();
    *visible = if now.is_some() { Visibility::Inherited } else { Visibility::Hidden };
    commands.entity(paper).despawn_children().with_children(|root| match tale.page {
        Some(Page::Letter(n)) => draw_letter(root, n, &style, settings.test),
        Some(Page::Book(only_done)) => draw_book(root, &tale, only_done, window.height(), &style),
        None => {}
    });
    *shown = now;
}

/// The letter unrolls when it is opened, while the game stands still.
#[derive(Component)]
struct Unroll(f32);

fn unroll(time: Res<Time<Real>>, mut letters: Query<(&mut Unroll, &mut UiTransform)>) {
    for (mut open, mut tf) in &mut letters {
        if open.0 < 1.0 {
            open.0 = (open.0 + time.delta_secs() / 0.35).min(1.0);
            tf.scale = Vec2::new(1.0, 1.0 - 0.85 * (1.0 - open.0).powi(3));
        }
    }
}

const BROWN: Color = Color::srgb(0.17, 0.09, 0.05);
const RUST: Color = Color::srgb(0.55, 0.08, 0.05);

fn written(style: &Style, text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    let font = TextFont {
        font: style.hand.clone().into(),
        weight: FontWeight(600),
        ..TextFont::from_font_size(size)
    };
    (Text::new(text), font, TextColor(color))
}

fn draw_letter(root: &mut ChildSpawnerCommands, n: usize, style: &Style, test: bool) {
    let letter = &LETTERS[n];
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
        p.spawn(written(style, letter.title, 30.0, BROWN));
        p.spawn(written(style, text(letter.id), 22.0, BROWN));
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(20.0),
            ..default()
        })
        .with_children(|line| {
            let task =
                if letter.task.is_empty() { String::new() } else { format!("Aufgabe: {}", letter.task) };
            line.spawn(written(style, task, 22.0, RUST));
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

/// Height of the log book on large screens.
const BOOK: f32 = 470.0;
/// How many finished quests are listed below the open ones.
const FEW: usize = 3;

fn draw_book(root: &mut ChildSpawnerCommands, tale: &Tale, only_done: bool, screen: f32, style: &Style) {
    let active = tale.quest().map(|q| q.goal);
    let picked = tale.quests.iter().find(|q| Some(q.goal) == tale.picked);
    let book = Node {
        width: Val::Vw(88.0),
        max_width: Val::Px(860.0),
        height: Val::Vh(93.0),
        max_height: Val::Px(BOOK),
        ..default()
    };
    let page = |left: bool| Node {
        width: Val::Percent(50.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(1.0),
        padding: UiRect {
            left: Val::Px(if left { 34.0 } else { 30.0 }),
            right: Val::Px(if left { 26.0 } else { 50.0 }),
            top: Val::Px(26.0),
            bottom: Val::Px(26.0),
        },
        ..default()
    };
    let heading = |p: &mut ChildSpawnerCommands, name: &str| {
        let gap = Node { margin: UiRect::top(Val::Px(5.0)), ..default() };
        p.spawn((written(style, name, 18.0, BROWN.with_alpha(0.9)), gap));
    };
    let line = |p: &mut ChildSpawnerCommands, quest: &Quest| {
        let row = Node {
            padding: UiRect::axes(Val::Px(8.0), Val::Px(if quest.done { 1.0 } else { 2.0 })),
            margin: UiRect::horizontal(Val::Px(-8.0)),
            column_gap: Val::Px(9.0),
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(Val::Px(6.0)),
            ..default()
        };
        let back = if picked == Some(quest) { RUST.with_alpha(0.28) } else { Color::NONE };
        let name = Name::new(format!("quest:{}", quest.goal.id()));
        p.spawn((row, BackgroundColor(back), Clickable, name, Button::Quest(quest.goal))).with_children(
            |r| {
                if quest.done {
                    r.spawn((written(style, &quest.title, 19.0, BROWN.with_alpha(0.82)), Strikethrough));
                    return;
                }
                let on = active == Some(quest.goal);
                r.spawn((
                    Node {
                        width: Val::Px(14.0),
                        height: Val::Px(14.0),
                        border: UiRect::all(Val::Px(2.0)),
                        border_radius: BorderRadius::MAX,
                        ..default()
                    },
                    BorderColor::all(if on { RUST } else { BROWN.with_alpha(0.75) }),
                    BackgroundColor(if on { RUST } else { Color::NONE }),
                ));
                r.spawn(written(style, &quest.title, 23.0, BROWN));
            },
        );
    };
    let button = |p: &mut ChildSpawnerCommands, text: &str, filled: bool, name: &str, action: Button| {
        p.spawn((
            Node {
                padding: UiRect::axes(Val::Px(17.0), Val::Px(5.0)),
                border: UiRect::all(Val::Px(2.0)),
                border_radius: BorderRadius::MAX,
                ..default()
            },
            BorderColor::all(RUST),
            BackgroundColor(if filled { RUST } else { Color::NONE }),
            Clickable,
            Name::new(name.to_owned()),
            action,
        ))
        .with_children(|b| {
            let color = if filled { Color::srgb(0.97, 0.91, 0.78) } else { RUST };
            b.spawn(written(style, text, 21.0, color));
        });
    };
    // Taps on the book do not close it.
    root.spawn((book, style.icon(Icon::Book, active.is_some()), Clickable)).with_children(|book| {
        book.spawn(page(true)).with_children(|p| {
            p.spawn(written(style, if only_done { "Erledigt" } else { "Logbuch" }, 30.0, BROWN));
            // Headings and quests with their heights; the latest finished ones first.
            let done: Vec<_> = tale.quests.iter().rev().filter(|q| q.done).collect();
            let mut list: Vec<(Result<&Quest, &str>, f32)> = Vec::new();
            let title = |name| (Err(name), 32.0);
            if only_done {
                list.extend(done.iter().map(|q| (Ok(*q), 26.0)));
            } else {
                list.extend(tale.quests.iter().filter(|q| q.goal == Goal::Start).map(|q| (Ok(q), 33.5)));
                for name in CHAPTERS {
                    let open = tale.quests.iter().filter(|q| !q.done && q.chapter() == name);
                    let open: Vec<_> = open.map(|q| (Ok(q), 33.5)).collect();
                    list.extend((!open.is_empty()).then(|| title(name)).into_iter().chain(open));
                }
            }
            // Without the margins, the title and the last line.
            let room = (screen * 0.93).min(BOOK) - 52.0 - 38.0 - 28.0;
            let few = [title("Erledigt")].into_iter().chain(done.iter().take(FEW).map(|q| (Ok(*q), 26.0)));
            let high = |list: &[(_, f32)]| list.iter().map(|l| l.1).sum::<f32>();
            let few: Vec<_> = few.collect();
            if !only_done && !done.is_empty() && high(&list) + high(&few) <= room {
                list.extend(few);
            }
            let mut leaves = vec![Vec::new()];
            for (i, entry) in list.iter().enumerate() {
                // A heading needs a quest below it.
                let next = list.get(i + 1).filter(|_| entry.0.is_err()).map_or(0.0, |n| n.1);
                if high(&leaves[leaves.len() - 1]) + entry.1 + next > room {
                    leaves.push(Vec::new());
                }
                leaves.last_mut().unwrap().push(*entry);
            }
            let with_picked =
                || leaves.iter().position(|l| l.iter().any(|e| e.0.ok() == picked && picked.is_some()));
            let leaf = tale.leaf.or_else(with_picked).unwrap_or(0).min(leaves.len() - 1);
            for entry in &leaves[leaf] {
                match entry.0 {
                    Ok(quest) => line(p, quest),
                    Err(name) => heading(p, name),
                }
            }
            if !only_done && tale.quests.iter().all(|q| q.done || q.goal == Goal::Start) {
                p.spawn(written(style, "Alles erledigt. Fortsetzung folgt.", 21.0, BROWN));
            }
            let row = Node { margin: UiRect::top(Val::Px(3.0)), column_gap: Val::Px(26.0), ..default() };
            p.spawn(row).with_children(|row| {
                let mut link = |text: String, name: &str, action: Button| {
                    row.spawn((
                        written(style, text, 19.0, RUST),
                        Clickable,
                        Name::new(name.to_owned()),
                        action,
                    ));
                };
                if leaves.len() > 1 {
                    let text = format!("Weiterblättern ({}/{})", leaf + 1, leaves.len());
                    link(text, "leaf", Button::Leaf((leaf + 1) % leaves.len()));
                }
                if only_done || done.len() > FEW || leaves.len() > 1 && !done.is_empty() {
                    let text =
                        if only_done { "Zurück".into() } else { format!("Erledigte ({})", done.len()) };
                    link(text, "done", Button::Done(!only_done));
                }
            });
        });
        book.spawn(page(false)).with_children(|p| {
            let Some(quest) = picked else { return };
            p.spawn(written(style, &quest.title, 28.0, BROWN));
            let kind = quest.chapter();
            let kind = if quest.done { format!("{kind}  ·  erledigt") } else { kind.into() };
            p.spawn(written(style, kind, 18.0, BROWN.with_alpha(0.9)));
            let words = Node { margin: UiRect::vertical(Val::Px(8.0)), flex_grow: 1.0, ..default() };
            p.spawn((written(style, &quest.text, 22.0, BROWN), words));
            p.spawn(Node { column_gap: Val::Px(9.0), ..default() }).with_children(|row| {
                if !quest.done {
                    let on = active == Some(quest.goal);
                    let text = match (quest.place.is_some(), on) {
                        (true, true) => "Weg wird gezeigt",
                        (true, false) => "Weg zeigen",
                        (false, true) => "Ist angeheftet",
                        (false, false) => "Anheften",
                    };
                    button(row, text, on, "follow", Button::Follow(quest.goal));
                }
                if let Some(n) = quest.letter {
                    button(row, "Brief lesen", false, "letter", Button::Letter(n));
                }
            });
        });
    });
}
