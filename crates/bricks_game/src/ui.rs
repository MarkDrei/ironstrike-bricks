//! Hit testing for clickable UI nodes, the same for mouse and touch.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::ui::{ComputedStackIndex, UiGlobalTransform};
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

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
        (&'static Name, &'static UiGlobalTransform, &'static InheritedVisibility),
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
            .filter(|(.., visible)| visible.get())
            .map(|(name, tf, _)| (name, tf.translation / scale))
            .map(|(name, p)| format!("\"{name}\":[{:.1},{:.1}]", p.x, p.y))
            .collect();
        format!("{{{}}}", all.join(","))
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
    mut click: ResMut<UiClick>,
) {
    let (window, cursor) = *window;
    let mouse =
        !touch.seen && cursor.grab_mode == CursorGrabMode::None && buttons.just_pressed(MouseButton::Left);
    let point = touches
        .iter_just_pressed()
        .next()
        .map(|t| t.start_position())
        .or_else(|| window.cursor_position().filter(|_| mouse));
    click.0 = point.and_then(|p| hits.at(p));
}
