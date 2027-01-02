//! Graphics and sound options with a small menu (button or G key). Level 0 is always full quality and the
//! default; test mode ignores saved choices, so screenshots show the full graphics.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::{CursorOptions, PrimaryWindow};

use crate::config::Settings;
use crate::player::MainCamera;
use crate::save::{load, store};
use crate::style::{self, ACCENT, DIM, FIELD, INK, Icon, Style, TEXT, panel, pill};
use crate::ui::{Clickable, UiClick, release};

const ROWS: [(&str, &[&str]); 11] = [
    ("Bildpunkte", &["100 %", "75 %", "50 %"]),
    ("Schatten", &["alle", "nur Sonne", "aus"]),
    ("Glatte Kanten", &["an", "aus"]),
    ("Leuchteffekt", &["an", "aus"]),
    ("Sichtweite", &["250 m", "190 m", "130 m"]),
    ("Texturen", &["an", "aus"]),
    ("Musik", &["an", "leise", "aus"]),
    ("Klang", &["an", "leise", "aus"]),
    ("Wegweiser", &["Licht und Richtung", "nur Richtung", "aus"]),
    ("Modelle", &["fein", "einfach"]),
    ("Stimmen", &["an", "leise", "aus"]),
];
const SCALES: [f32; 3] = [1.0, 0.75, 0.5];

#[derive(Resource)]
pub struct Graphics {
    /// Chosen level per row of `ROWS`, 0 = best.
    pub levels: [usize; ROWS.len()],
    pub open: bool,
}

impl Graphics {
    pub fn sky_shadows(&self) -> bool {
        self.levels[1] < 2
    }

    /// How far the world is built around the player, in chunks.
    pub fn view_chunks(&self) -> i32 {
        [8, 6, 4][self.levels[4]]
    }

    /// Loudness of music, voices and everything else.
    pub fn music(&self) -> f32 {
        [1.0, 0.4, 0.0][self.levels[6]]
    }

    #[cfg_attr(not(any(windows, target_arch = "wasm32")), allow(dead_code))]
    pub fn voices(&self) -> f32 {
        [1.0, 0.4, 0.0][self.levels[10]]
    }

    pub fn effects(&self) -> f32 {
        [1.0, 0.4, 0.0][self.levels[7]]
    }

    /// 0 = lights and compass, 1 = compass only, 2 = nothing shows the way.
    pub fn guide(&self) -> usize {
        self.levels[8]
    }

    /// Large models like the oven with all details when they are close.
    pub fn fine_models(&self) -> bool {
        self.levels[9] == 0
    }

    pub fn textures(&self) -> bool {
        self.levels[5] == 0
    }

    pub fn fire_shadows(&self) -> bool {
        self.levels[1] == 0
    }
}

/// One digit per row, e.g. "1200"; anything missing or invalid means full quality.
fn parse(text: &str) -> [usize; ROWS.len()] {
    let mut levels = [0; ROWS.len()];
    for ((level, (_, options)), c) in levels.iter_mut().zip(ROWS).zip(text.chars()) {
        *level = c.to_digit(10).map(|d| d as usize).filter(|&d| d < options.len()).unwrap_or(0);
    }
    levels
}

#[derive(Component)]
struct MenuButton;
#[derive(Component)]
struct Menu;
#[derive(Component)]
struct Row(usize);
/// The chosen option of a row.
#[derive(Component)]
struct Choice(usize);
/// Camera and image that enlarge the smaller 3D picture to the window.
#[derive(Component)]
struct Upscaler;

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        let settings = app.world().resource::<Settings>();
        let saved = if settings.test { None } else { load("gfx") };
        let chosen = settings.gfx.clone().or(saved).unwrap_or_default();
        let mut levels = parse(&chosen);
        // In the browser the simple models, unless chosen otherwise (user decision 2027-01-01).
        if cfg!(target_arch = "wasm32") && !settings.test && chosen.len() < 10 {
            levels[9] = 1;
        }
        let open = settings.menu;
        app.insert_resource(Graphics { levels, open })
            .add_systems(Startup, spawn)
            .add_systems(Update, (menu, apply).chain());
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>, style: Res<Style>) {
    if !settings.test || settings.menu {
        commands.spawn((style.corner(1, Icon::Options), MenuButton));
    }
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            GlobalZIndex(10),
            Visibility::Hidden,
            // Next to the panel.
            Clickable,
            MenuButton,
            Menu,
        ))
        .with_children(|root| {
            root.spawn((
                panel(Node {
                    // Two columns, so it fits on a phone.
                    display: Display::Grid,
                    grid_template_columns: RepeatedGridTrack::auto(2),
                    row_gap: Val::Px(3.0),
                    column_gap: Val::Px(6.0),
                    padding: UiRect::all(Val::Px(16.0)),
                    ..default()
                }),
                Clickable,
            ))
            .with_children(|panel| {
                // Side by side and flat: on a low screen the panel must not reach the corner buttons.
                panel.spawn(style::text("Optionen", 20.0, TEXT));
                panel.spawn((pill(true), MenuButton)).with_children(|b| {
                    b.spawn(style::text("Fertig", 15.0, INK));
                });
                for (i, (name, _)) in ROWS.into_iter().enumerate() {
                    let row = Node {
                        min_width: Val::Px(230.0),
                        justify_content: JustifyContent::SpaceBetween,
                        column_gap: Val::Px(18.0),
                        padding: UiRect::axes(Val::Px(14.0), Val::Px(6.0)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    };
                    let name_tag = Name::new(format!("gfx{i}"));
                    panel.spawn((row, BackgroundColor(FIELD), Clickable, name_tag, Row(i))).with_children(
                        |r| {
                            r.spawn(style::text(name, 15.0, DIM));
                            r.spawn((style::text("", 15.0, TEXT), Choice(i)));
                        },
                    );
                }
            });
        });
}

fn menu(
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    buttons: Query<(), With<MenuButton>>,
    rows: Query<&Row>,
    mut choices: Query<(&Choice, &mut Text, &mut TextColor)>,
    mut root: Single<&mut Visibility, With<Menu>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    settings: Res<Settings>,
    mut gfx: ResMut<Graphics>,
) {
    if keys.just_pressed(KeyCode::KeyG) || click.0.is_some_and(|e| buttons.contains(e)) {
        gfx.open = !gfx.open;
        if gfx.open {
            release(&mut cursor);
        }
    }
    **root = if gfx.open { Visibility::Inherited } else { Visibility::Hidden };
    if let Some(&Row(i)) = click.0.and_then(|e| rows.get(e).ok()) {
        gfx.levels[i] = (gfx.levels[i] + 1) % ROWS[i].1.len();
        if !settings.test {
            store("gfx", &gfx.levels.map(|l| l.to_string()).concat());
        }
    }
    for (&Choice(i), mut text, mut color) in &mut choices {
        text.set_if_neq(Text::new(ROWS[i].1[gfx.levels[i]]));
        color.set_if_neq(TextColor(if gfx.levels[i] == 0 { ACCENT } else { TEXT }));
    }
}

/// Puts the levels into effect; shadows are read by the lights themselves.
fn apply(
    mut commands: Commands,
    gfx: Res<Graphics>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera: Single<Entity, With<MainCamera>>,
    upscalers: Query<Entity, With<Upscaler>>,
    mut images: ResMut<Assets<Image>>,
    mut done: Local<Option<([usize; ROWS.len()], UVec2)>>,
) {
    let now = Some((gfx.levels, window.physical_size()));
    if *done == now {
        return;
    }
    *done = now;
    let [scale, _, msaa, bloom, ..] = gfx.levels;
    let mut camera = commands.entity(*camera);
    camera.insert(if msaa == 0 { Msaa::Sample4 } else { Msaa::Off });
    if bloom == 0 {
        camera.insert(Bloom::NATURAL);
    } else {
        camera.remove::<Bloom>();
    }
    if scale == 0 {
        camera.insert(RenderTarget::default());
    } else {
        let size = (window.physical_size().as_vec2() * SCALES[scale]).as_uvec2().max(UVec2::ONE);
        let image =
            images.add(Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None));
        camera.insert(RenderTarget::Image(ImageRenderTarget { handle: image.clone(), scale_factor: 1.0 }));
        commands.spawn((Camera2d, Camera { order: 1, ..default() }, Msaa::Off, Upscaler));
        commands.spawn((
            ImageNode { image, image_mode: NodeImageMode::Stretch, ..default() },
            Node {
                position_type: PositionType::Absolute,
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                ..default()
            },
            // Behind the dark edge of unease (`dread.rs`), too.
            GlobalZIndex(-2),
            Upscaler,
        ));
    }
    for old in &upscalers {
        commands.entity(old).despawn();
    }
}
