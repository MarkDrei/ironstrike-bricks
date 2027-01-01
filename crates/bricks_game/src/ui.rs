//! Hit testing for clickable UI nodes, the same for mouse and touch.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{ComputedStackIndex, UiGlobalTransform};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use crate::pad::Pad;
use crate::touch::TouchState;

#[derive(Component)]
pub struct Clickable;

/// The node pressed in this frame, if any.
#[derive(Resource, Default)]
pub struct UiClick(pub Option<Entity>);

#[derive(SystemParam)]
pub struct UiHits<'w, 's> {
    nodes: Query<
        'w,
        's,
        (
            Entity,
            &'static ComputedNode,
            &'static UiGlobalTransform,
            &'static InheritedVisibility,
            &'static ComputedStackIndex,
        ),
        With<Clickable>,
    >,
    names: Query<
        'w,
        's,
        (&'static Name, &'static UiGlobalTransform, &'static InheritedVisibility, Entity),
        With<Clickable>,
    >,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
}

impl UiHits<'_, '_> {
    /// Names and centres of the visible buttons as JSON, for the tests.
    #[allow(dead_code)] // web only
    pub fn positions(&self) -> String {
        let scale = self.window.scale_factor();
        let all: Vec<_> = (self.names.iter())
            .filter(|(_, _, visible, _)| visible.get())
            .map(|(name, tf, ..)| (name, tf.translation / scale))
            .map(|(name, p)| format!("\"{name}\":[{:.1},{:.1}]", p.x, p.y))
            .collect();
        format!("{{{}}}", all.join(","))
    }

    /// The centre of the nearest uncovered button in a direction, for gamepads.
    pub fn next(&self, from: Vec2, way: Vec2) -> Option<Vec2> {
        let far = |p: &Vec2| (*p - from).dot(way) + 2.0 * (*p - from).perp_dot(way).abs();
        (self.names.iter())
            .filter(|(_, _, visible, _)| visible.get())
            .map(|(_, tf, _, e)| (tf.translation / self.window.scale_factor(), e))
            .filter(|&(p, e)| (p - from).dot(way) > 4.0 && self.at(p) == Some(e))
            .map(|(p, _)| p)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
    }

    /// The topmost clickable node at a point in window (logical) pixels.
    pub fn at(&self, point: Vec2) -> Option<Entity> {
        let p = point * self.window.scale_factor();
        self.nodes
            .iter()
            .filter(|(_, node, tf, visible, _)| visible.get() && node.contains_point(**tf, p))
            .max_by_key(|(.., index)| index.0)
            .map(|(e, ..)| e)
    }
}

/// Free the mouse for a menu; returns whether it was captured.
pub fn release(cursor: &mut CursorOptions) -> bool {
    let was = cursor.grab_mode != CursorGrabMode::None;
    cursor.grab_mode = CursorGrabMode::None;
    cursor.visible = true;
    was
}

/// Capture the mouse for looking around.
pub fn capture(cursor: &mut CursorOptions) {
    cursor.grab_mode = CursorGrabMode::Locked;
    cursor.visible = false;
}

pub fn ui_click(
    hits: UiHits,
    touches: Res<Touches>,
    touch: Res<TouchState>,
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<(&Window, &CursorOptions), With<PrimaryWindow>>,
    pad: Res<Pad>,
    mut click: ResMut<UiClick>,
) {
    let (window, cursor) = *window;
    let mouse =
        !touch.seen && cursor.grab_mode == CursorGrabMode::None && buttons.just_pressed(MouseButton::Left);
    let point = touches
        .iter_just_pressed()
        .next()
        .map(|t| t.start_position())
        .or_else(|| window.cursor_position().filter(|_| mouse))
        .or(pad.click);
    click.0 = point.and_then(|p| hits.at(p));
}
