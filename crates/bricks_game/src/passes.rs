//! Draws solid and transparent things in one render pass. The engine uses two, and phones (which draw in
//! small tiles) would have to write the whole picture to memory in between, four times over because of the
//! smoothed edges, and read it back. Here only the finished picture leaves the graphics chip.
//! Near things are drawn first, so what they hide is never coloured.

use std::collections::HashMap;

use bevy::camera::Viewport;
use bevy::camera::primitives::Aabb;
use bevy::core_pipeline::Core3dSystems;
use bevy::core_pipeline::core_3d::{AlphaMask3d, Opaque3d, Transparent3d};
use bevy::core_pipeline::core_3d::{main_opaque_pass_3d, main_transparent_pass_3d};
use bevy::core_pipeline::schedule::Core3d;
use bevy::ecs::schedule::ScheduleCleanupPolicy::RemoveSystemsOnly;
use bevy::prelude::*;
use bevy::render::batching::sort_binned_render_phase;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_phase::{ViewBinnedRenderPhases, ViewSortedRenderPhases};
use bevy::render::render_resource::{RenderPassDescriptor, StoreOp};
use bevy::render::renderer::{RenderContext, ViewQuery};
use bevy::render::view::{ExtractedView, ViewDepthStencilTexture, ViewTarget};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems};

use crate::player::MainCamera;

pub struct PassesPlugin;

impl Plugin for PassesPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
        let removed = [
            render.remove_systems_in_set(Core3d, main_opaque_pass_3d, RemoveSystemsOnly),
            render.remove_systems_in_set(Core3d, main_transparent_pass_3d, RemoveSystemsOnly),
        ];
        assert!(removed.iter().all(|r| matches!(r, Ok(1))), "the engine draws differently: {removed:?}");
        render
            .init_resource::<Distances>()
            .add_systems(Core3d, main_pass.in_set(Core3dSystems::MainPass))
            .add_systems(ExtractSchedule, measure)
            .add_systems(
                Render,
                near_first.in_set(RenderSystems::PhaseSort).after(sort_binned_render_phase::<Opaque3d>),
            );
    }
}

/// From the camera to the far side of everything visible.
#[derive(Resource, Default)]
struct Distances(HashMap<Entity, f32>);

fn measure(
    mut distances: ResMut<Distances>,
    camera: Extract<Query<&GlobalTransform, With<MainCamera>>>,
    things: Extract<Query<(Entity, &GlobalTransform, &Aabb, &ViewVisibility), With<Mesh3d>>>,
) {
    let Ok(eye) = camera.single() else { return };
    distances.0.clear();
    distances.0.extend(things.iter().filter(|(.., seen)| seen.get()).map(|(e, at, bounds, _)| {
        let centre = at.transform_point(bounds.center.into());
        // The sky surrounds the camera; its size puts it last.
        (e, centre.distance(eye.translation()) + at.radius_vec3a(bounds.half_extents))
    }));
}

fn near_first(distances: Res<Distances>, mut phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>) {
    for phase in phases.values_mut() {
        phase.batchable_meshes.sort_by_cached_key(|_, bin| {
            let first = bin.entities().keys().next().and_then(|e| distances.0.get(&e.id()));
            first.map_or(u32::MAX, |d| (d * 16.0) as u32)
        });
    }
}

fn main_pass(
    world: &World,
    view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
    masked: Res<ViewBinnedRenderPhases<AlphaMask3d>>,
    transparent: Res<ViewSortedRenderPhases<Transparent3d>>,
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, extracted, target, depth) = view.into_inner();
    let id = &extracted.retained_view_entity;
    let (Some(opaque), Some(masked), Some(transparent)) =
        (opaque.get(id), masked.get(id), transparent.get(id))
    else {
        return;
    };
    let mut color = target.get_color_attachment();
    if color.resolve_target.is_some() {
        // Nobody reads the four samples per pixel later, only the picture made of them.
        color.ops.store = StoreOp::Discard;
    }
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("main_pass"),
        color_attachments: &[Some(color)],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Discard)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = Viewport::from_viewport_and_override(camera.viewport.as_ref(), None) {
        pass.set_camera_viewport(&viewport);
    }
    let drawn = [
        opaque.render(&mut pass, world, entity),
        masked.render(&mut pass, world, entity),
        transparent.render(&mut pass, world, entity),
    ];
    for error in drawn.into_iter().filter_map(Result::err) {
        error!("could not draw: {error:?}");
    }
}
