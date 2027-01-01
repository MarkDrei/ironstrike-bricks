//! The look of the whole overlay in one place: fonts, colours, panels, and the drawn symbols and
//! letter (`style.wesl`).

use bevy::asset::embedded_asset;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use bevy::text::Font;

/// Dark glass of panels, and the lighter fields on them.
pub const PANEL: Color = Color::srgba(0.035, 0.05, 0.085, 0.95);
pub const FIELD: Color = Color::srgba(0.75, 0.85, 1.0, 0.03);
pub const LINE: Color = Color::srgba(0.75, 0.85, 1.0, 0.09);
pub const TEXT: Color = Color::srgb(0.94, 0.96, 0.98);
pub const DIM: Color = Color::srgb(0.6, 0.66, 0.74);
/// What is chosen or can be done.
pub const ACCENT: Color = Color::srgb(0.33, 0.88, 0.76);
/// Everything about tasks.
pub const GOLD: Color = Color::srgb(1.0, 0.79, 0.36);
pub const RED: Color = Color::srgb(1.0, 0.45, 0.42);
/// Writing on accent and on parchment.
pub const INK: Color = Color::srgb(0.02, 0.08, 0.08);

/// Drawings in `style.wesl`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Icon {
    Up = 0,
    Down = 1,
    Boat = 4,
    Leave = 5,
    WorldDown = 6,
    WorldUp = 7,
    Bag = 8,
    Console = 9,
    Pause = 10,
    Options = 11,
    Heart = 12,
    Berry = 13,
    Moon = 14,
    Bolt = 15,
    Log = 16,
    Anchor = 17,
    Shield = 18,
    /// An apple core, for hunger.
    Core = 19,
    Stick = 20,
    Knob = 21,
    Tick = 22,
    Cross = 23,
    Parchment = 30,
    Wax = 31,
    /// The open log book; "pressed" with the ribbon of the active quest.
    Book = 32,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, PartialEq)]
pub struct Drawing {
    #[uniform(0)]
    look: Look,
}

#[derive(ShaderType, Clone, PartialEq)]
struct Look {
    kind: f32,
    state: f32,
    unused: Vec2,
    color: LinearRgba,
}

impl UiMaterial for Drawing {
    fn fragment_shader() -> ShaderRef {
        "embedded://bricks_game/style.wesl".into()
    }
}

#[derive(Resource)]
pub struct Style {
    drawings: HashMap<(Icon, bool), Handle<Drawing>>,
    /// Handwriting of the letters.
    pub hand: Handle<Font>,
}

impl Style {
    /// A round button with a symbol, or one of the special drawings.
    pub fn icon(&self, icon: Icon, pressed: bool) -> MaterialNode<Drawing> {
        MaterialNode(self.drawings.get(&(icon, pressed)).cloned().unwrap_or_default())
    }

    /// Round button in the top right corner, counted from the right; the page's own fullscreen
    /// button is number 0.
    pub fn corner(&self, place: u32, icon: Icon) -> impl Bundle {
        (self.corner_node(place), self.icon(icon, false), crate::ui::Clickable)
    }

    pub fn corner_node(&self, place: u32) -> Node {
        let size = Val::Px(40.0);
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(8.0),
            right: Val::Px(8.0 + 47.0 * place as f32),
            width: size,
            height: size,
            ..default()
        }
    }
}

pub fn text(text: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    (Text::new(text), TextFont::from_font_size(size), TextColor(color))
}

/// Soft shadow that keeps writing readable on any background.
pub fn halo() -> TextShadow {
    TextShadow { offset: Vec2::splat(1.0), color: Color::srgba(0.0, 0.0, 0.0, 0.75) }
}

/// A floating panel of dark glass.
pub fn panel(node: Node) -> impl Bundle {
    let shadow = Color::srgba(0.0, 0.0, 0.0, 0.45);
    (
        Node { border: UiRect::all(Val::Px(1.0)), border_radius: BorderRadius::all(Val::Px(16.0)), ..node },
        BackgroundColor(PANEL),
        BorderColor::all(LINE),
        BoxShadow::new(shadow, Val::ZERO, Val::Px(6.0), Val::ZERO, Val::Px(22.0)),
    )
}

/// Shape of a text button; `bright` ones are the main action.
pub fn pill(bright: bool) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(Val::Px(16.0), Val::Px(8.0)),
            align_self: AlignSelf::FlexStart,
            justify_content: JustifyContent::Center,
            border: UiRect::all(Val::Px(1.0)),
            border_radius: BorderRadius::MAX,
            ..default()
        },
        BackgroundColor(if bright { ACCENT } else { FIELD }),
        BorderColor::all(if bright { Color::NONE } else { LINE }),
        crate::ui::Clickable,
    )
}

pub struct StylePlugin;

impl Plugin for StylePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "style.wesl");
        app.add_plugins(UiMaterialPlugin::<Drawing>::default());
        let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
        // Replaces Bevy's own font, which has no umlauts.
        let plain = Font::from_bytes(include_bytes!("../fonts/ChakraPetch-Medium.ttf").to_vec());
        let _ = fonts.insert(AssetId::default(), plain);
        let hand = fonts.add(Font::from_bytes(include_bytes!("../fonts/Caveat.ttf").to_vec()));

        let mut all = app.world_mut().resource_mut::<Assets<Drawing>>();
        let mut drawings = HashMap::default();
        let mut draw = |icon: Icon, pressed: bool, state: f32, color: Color| {
            let look = Look { kind: icon as u32 as f32, state, unused: Vec2::ZERO, color: color.into() };
            drawings.insert((icon, pressed), all.add(Drawing { look }));
        };
        use Icon::*;
        for icon in [
            Up, Down, Boat, Leave, WorldDown, WorldUp, Bag, Console, Pause, Options, Log, Anchor, Book,
            Shield, Tick, Cross,
        ] {
            draw(icon, false, 0.0, ACCENT);
            draw(icon, true, 1.0, ACCENT);
        }
        for icon in [Stick, Knob, Parchment, Wax] {
            draw(icon, false, 0.0, ACCENT);
        }
        draw(Core, false, 2.0, GOLD);
        draw(Core, true, 2.0, RED);
        for (gauge, _, color) in crate::needs::Gauge::ALL {
            draw(gauge.icon(), false, 2.0, color);
        }
        app.insert_resource(Style { drawings, hand });
    }
}
