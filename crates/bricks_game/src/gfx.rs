//! Graphics options with a small menu (button or G key). Level 0 is always full quality and the
//! default; test mode ignores saved choices, so screenshots show the full graphics.

use bevy::camera::{ImageRenderTarget, RenderTarget};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::config::Settings;
use crate::player::MainCamera;
use crate::ui::{Clickable, UiClick};

// The built-in font has no umlauts.
const ROWS: [(&str, &[&str]); 5] = [
    ("Bildpunkte", &["100 %", "75 %", "50 %"]),
    ("Schatten", &["Sonne, Mond und Feuer", "nur Sonne und Mond", "aus"]),
    ("Glatte Kanten", &["an", "aus"]),
    ("Leuchteffekt", &["an", "aus"]),
    ("Sichtweite", &["250 m", "190 m", "130 m"]),
];
const SCALES: [f32; 3] = [1.0, 0.75, 0.5];

#[derive(Resource)]
pub struct Graphics {
    /// Chosen level per row of `ROWS`, 0 = best.
    pub levels: [usize; ROWS.len()],
    open: bool,
}

impl Graphics {
    pub fn sky_shadows(&self) -> bool {
        self.levels[1] < 2
    }

    /// How far the world is built around the player, in chunks.
    pub fn view_chunks(&self) -> i32 {
        [8, 6, 4][self.levels[4]]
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
/// Camera and image that enlarge the smaller 3D picture to the window.
#[derive(Component)]
struct Upscaler;

pub struct GraphicsPlugin;

impl Plugin for GraphicsPlugin {
    fn build(&self, app: &mut App) {
        let settings = app.world().resource::<Settings>();
        let saved = if settings.test { None } else { load() };
        let levels = parse(&settings.gfx.clone().or(saved).unwrap_or_default());
        let open = settings.menu;
        app.insert_resource(Graphics { levels, open })
            .add_systems(Startup, spawn)
            .add_systems(Update, (menu, apply).chain());
    }
}

fn spawn(mut commands: Commands, settings: Res<Settings>) {
    let label = |text: &str| (Text::new(text), TextFont::from_font_size(16.0), TextColor(Color::WHITE));
    let dark = BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.45));
    let pad = UiRect::axes(Val::Px(12.0), Val::Px(9.0));
    if !settings.test || settings.menu {
        commands.spawn((
            label("Grafik"),
            dark,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(6.0),
                // Leaves room for the page's fullscreen button on phones.
                right: Val::Px(96.0),
                padding: pad,
                ..default()
            },
            Clickable,
            MenuButton,
        ));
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
            Menu,
        ))
        .with_children(|root| {
            root.spawn((
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    padding: pad,
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.06, 0.09, 0.85)),
                Clickable,
            ))
            .with_children(|panel| {
                for i in 0..ROWS.len() {
                    panel.spawn((label(""), dark, Node { padding: pad, ..default() }, Clickable, Row(i)));
                }
                panel.spawn((
                    label("Fertig"),
                    dark,
                    Node { padding: pad, ..default() },
                    Clickable,
                    MenuButton,
                ));
            });
        });
}

fn menu(
    keys: Res<ButtonInput<KeyCode>>,
    click: Res<UiClick>,
    buttons: Query<(), With<MenuButton>>,
    mut rows: Query<(Entity, &Row, &mut Text)>,
    mut root: Single<&mut Visibility, With<Menu>>,
    mut cursor: Single<&mut CursorOptions, With<PrimaryWindow>>,
    settings: Res<Settings>,
    mut gfx: ResMut<Graphics>,
) {
    if keys.just_pressed(KeyCode::KeyG) || click.0.is_some_and(|e| buttons.contains(e)) {
        gfx.open = !gfx.open;
        if gfx.open {
            cursor.grab_mode = CursorGrabMode::None;
            cursor.visible = true;
        }
    }
    **root = if gfx.open { Visibility::Inherited } else { Visibility::Hidden };
    for (e, &Row(i), mut text) in &mut rows {
        let (name, options) = ROWS[i];
        if click.0 == Some(e) {
            gfx.levels[i] = (gfx.levels[i] + 1) % options.len();
            if !settings.test {
                save(&gfx.levels.map(|l| l.to_string()).concat());
            }
        }
        text.set_if_neq(Text::new(format!("{name}: {}", options[gfx.levels[i]])));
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
    let [scale, _, msaa, bloom, _] = gfx.levels;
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
            GlobalZIndex(-1),
            Upscaler,
        ));
    }
    for old in &upscalers {
        commands.entity(old).despawn();
    }
}

#[cfg(target_arch = "wasm32")]
fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

#[cfg(target_arch = "wasm32")]
fn load() -> Option<String> {
    storage()?.get_item("gfx").ok()?
}

#[cfg(target_arch = "wasm32")]
fn save(levels: &str) {
    // Private browsing may refuse storage; the choice then lasts until the page closes.
    let _ = storage().map(|s| s.set_item("gfx", levels));
}

/// Next to the program, so the unzipped game stays self-contained.
#[cfg(not(target_arch = "wasm32"))]
fn file() -> Option<std::path::PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name("grafik.txt"))
}

#[cfg(not(target_arch = "wasm32"))]
fn load() -> Option<String> {
    std::fs::read_to_string(file()?).ok()
}

#[cfg(not(target_arch = "wasm32"))]
fn save(levels: &str) {
    if let Some(Err(e)) = file().map(|f| std::fs::write(f, levels)) {
        warn!("could not save graphics options: {e}");
    }
}
