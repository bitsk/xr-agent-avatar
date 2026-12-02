// SPDX-License-Identifier: GPL-3.0-or-later
//! Companion placement at the presentation boundary. Agent messages select a
//! state and a semantic target. Only the compositor supplies spatial geometry.
pub use hyperspace_scene::backend::CompanionModel as Model;
use hyperspace_scene::backend::CompanionScene;
use hyperspace_scene::spatial::{Frame, add, dot, scale, sub};
use serde::Deserialize;

pub mod mesh;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Skin {
    #[default]
    OpticalCrystalCore,
    OrigamiSkyBird,
    PorcelainSpirit,
    LightOnly,
}

impl Skin {
    pub fn model(self) -> Model {
        match self {
            Self::OpticalCrystalCore => Model::Crystal,
            Self::OrigamiSkyBird => Model::Bird,
            Self::PorcelainSpirit => Model::Porcelain,
            Self::LightOnly => Model::Dot,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkinRequest {
    pub skin: Skin,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
pub enum Presence {
    #[default]
    Docked,
    Deictic {
        surface_id: String,
        window_server_generation: String,
    },
    Working {
        progress_percent: Progress,
    },
}

impl Presence {
    pub fn progress(&self) -> Option<f32> {
        match self {
            Self::Working { progress_percent } => Some(f32::from(progress_percent.0) / 100.0),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(try_from = "u8")]
pub struct Progress(u8);

impl TryFrom<u8> for Progress {
    type Error = &'static str;

    fn try_from(percent: u8) -> Result<Self, Self::Error> {
        if percent > 100 {
            return Err("companion progress must be between 0 and 100");
        }
        Ok(Self(percent))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub position: [f32; 3],
    pub orientation: [f32; 4],
    /// Radians, in OpenXR order: left, right, up, down.
    pub fov: [f32; 4],
}

#[derive(Clone, Copy, Debug)]
pub struct Presentation {
    pub model: Model,
    pub position: [f32; 3],
    pub radius_m: f32,
    /// A world-facing orientation for the body and a view-facing halo.
    pub yaw_rad: f32,
    pub halo_progress: Option<f32>,
    pub deictic: bool,
}

const SAFE_DISTANCE: f32 = 0.60;
const WINDOW_GAP_RAD: f32 = 3.0 * std::f32::consts::PI / 180.0;
const BODY_RADIUS: f32 = 0.105;
const RETRACT_FOV: f32 = 50.0;

pub fn present(scene: CompanionScene<'_>, eyes: [Eye; 2]) -> Option<Presentation> {
    present_avoiding(scene, eyes, std::iter::empty())
}

pub fn present_avoiding(scene: CompanionScene<'_>, eyes: [Eye; 2], obstacles: impl Iterator<Item=Frame> + Clone) -> Option<Presentation> {
    let fov_deg = eyes
        .iter()
        .map(|eye| (eye.fov[1] - eye.fov[0]).to_degrees())
        .fold(f32::INFINITY, f32::min);
    let compact = scene.fullscreen || fov_deg < RETRACT_FOV;
    let deictic = scene.target.is_some();
    let model = if compact && scene.model != Model::Dot {
        if deictic || scene.progress.is_some() {
            Model::Capsule
        } else {
            Model::Dot
        }
    } else {
        scene.model
    };
    let halo_progress = scene.progress.filter(|_| !compact && model != Model::Dot);
    let dock = scene.dock;
    let body_radius = match model {
        Model::Dot => 0.014,
        Model::Capsule => 0.030,
        _ => BODY_RADIUS,
    };
    let clearance = if halo_progress.is_some() {
        body_radius * 1.28
    } else {
        body_radius
    };
    let dock_edge = |side: f32| {
        let edge = dock.point([dock.logical[0] * (0.5 + side * 0.5), 0.0], 0.0);
        add(
            edge,
            add(
                scale(dock.right, side * clearance * 2.2),
                scale(dock.down, -clearance * 3.4),
            ),
        )
    };
    let dock_center = dock.point([dock.logical[0] * 0.5, dock.logical[1]], clearance);
    let toward = |frame: Frame, side: f32| {
        let edge = frame.point([frame.logical[0] * (0.5 + side * 0.5), 0.0], 0.0);
        let distance = norm(sub(edge, eyes[0].position));
        let lateral = distance * WINDOW_GAP_RAD.tan() + clearance * 1.4;
        add(
            edge,
            add(
                scale(frame.right, side * lateral),
                scale(frame.down, -clearance * 1.6),
            ),
        )
    };
    let perched = scene
        .target
        .filter(|_| !compact && model != Model::Dot)
        .map(|(frame, _)| frame);
    let eye_centroid = scale(add(eyes[0].position, eyes[1].position), 0.5);
    let [left, right, up, down] = eyes[0].fov;
    let hud_edge = |yaw: f32, vertical: f32| {
        let direction = [yaw.tan() * 0.60, vertical.tan() * 0.36, -1.0];
        // Ordinary peripheral bodies stay at the dock's binocular distance.
        // Keep the compact indicator's established angular size.
        let direction = if compact {
            direction
        } else {
            let distance =
                norm(sub(dock.position, eye_centroid)).clamp(SAFE_DISTANCE + clearance, 2.2);
            scale(direction, distance / norm(direction))
        };
        add(eye_centroid, rotate(eyes[0].orientation, direction))
    };
    let dock_up = scale(dock.down, -1.0);
    let peripheral = [
        dock_edge(1.0),
        dock_edge(-1.0),
        add(dock_edge(1.0), scale(dock_up, clearance * 3.0)),
        add(dock_edge(-1.0), scale(dock_up, clearance * 3.0)),
    ];
    let anchored: &[Option<[f32; 3]>] = if model == Model::Dot {
        &[Some(dock_center)]
    } else {
        &[
            perched.map(|frame| toward(frame, 1.0)),
            perched.map(|frame| toward(frame, -1.0)),
            Some(peripheral[0]),
            Some(peripheral[1]),
            Some(peripheral[2]),
            Some(peripheral[3]),
            compact.then_some(dock_center),
            scene.focus.map(|f| toward(f, 1.0)),
            scene.focus.map(|f| toward(f, -1.0)),
        ]
    };
    // The world-space dock can leave both lenses when the user looks away
    // or tilts the headset. Prefer its physical anchor, then try peripheral
    // binocular positions. Every candidate obeys the same text exclusion.
    let peripheral_view = [(right, up), (left, up), (right, 0.), (left, 0.), (right, down), (left, down)];
    let position = anchored
        .iter()
        .copied()
        .flatten()
        .chain(peripheral_view.into_iter().map(|(x, y)| hud_edge(x, y)))
        .find(|&centre| {
            eyes.iter().all(|eye| {
                in_view(*eye, centre, clearance)
                    && !obstacles.clone().any(|f| overlaps(*eye, f, centre, clearance))
                    && !scene
                        .focus
                        .is_some_and(|frame| overlaps(*eye, frame, centre, clearance))
                    && !perched.is_some_and(|frame| overlaps(*eye, frame, centre, clearance))
            })
        })?;
    let to_eye = sub(eye_centroid, position);
    Some(Presentation {
        model,
        position,
        radius_m: body_radius,
        yaw_rad: to_eye[0].atan2(to_eye[2]),
        halo_progress,
        deictic,
    })
}

fn norm(vector: [f32; 3]) -> f32 {
    dot(vector, vector).sqrt()
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    hyperspace_scene::spatial::cross(a, b)
}

fn in_view(eye: Eye, centre: [f32; 3], radius: f32) -> bool {
    let delta = sub(centre, eye.position);
    if norm(delta) - radius < SAFE_DISTANCE {
        return false;
    }
    let [x, y, z, w] = eye.orientation;
    let [x, y, z] = rotate([-x, -y, -z, w], delta);
    let [left, right, up, down] = eye.fov;
    let side = |axis: f32, angle: f32| axis * angle.cos() - z * angle.sin();
    side(x, -left) >= radius
        && side(-x, right) >= radius
        && side(-y, up) >= radius
        && side(y, -down) >= radius
}

fn rotate([x, y, z, w]: [f32; 4], vector: [f32; 3]) -> [f32; 3] {
    let axis = [x, y, z];
    add(
        vector,
        scale(cross(axis, add(cross(axis, vector), scale(vector, w))), 2.0),
    )
}

fn overlaps(eye: Eye, frame: Frame, centre: [f32; 3], radius: f32) -> bool {
    // Separate conservative angular bounds for small patches preserve
    // usable space near the upper corners of large or curved windows.
    let direction = sub(centre, eye.position);
    let distance = norm(direction);
    let look = scale(direction, distance.recip());
    let object_angle = (radius / distance).asin() + WINDOW_GAP_RAD;
    let patch_radius = (frame.size[0] / 8.0).hypot(frame.size[1] / 6.0);
    (0..12).any(|patch| {
        let point = frame.point(
            [
                frame.logical[0] * ((patch % 4) as f32 + 0.5) / 4.0,
                frame.logical[1] * ((patch / 4) as f32 + 0.5) / 3.0,
            ],
            0.0,
        );
        let delta = sub(point, eye.position);
        let window_distance = norm(delta);
        window_distance <= patch_radius
            || dot(look, delta)
                >= window_distance * ((patch_radius / window_distance).asin() + object_angle).cos()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eyes(fov: f32) -> [Eye; 2] {
        let limit = fov.to_radians() / 2.0;
        [-0.032, 0.032].map(|x| Eye {
            position: [x, 1.6, 0.0],
            orientation: [0.0, 0.0, 0.0, 1.0],
            fov: [-limit, limit, limit, -limit],
        })
    }

    #[test]
    fn retraction_uses_runtime_fov_and_cinema_without_changing_skin() {
        let dock = Frame::new([0.0, 1.15, -1.72], [0.65, 0.13], [650., 130.], [0.; 3]);
        let active = Presence::Working {
            progress_percent: Progress::try_from(57).unwrap(),
        };
        let view = |fov, cinema| {
            present(
                CompanionScene {
                    model: Model::Porcelain,
                    dock,
                    focus: None,
                    target: None,
                    progress: active.progress(),
                    fullscreen: cinema,
                },
                eyes(fov),
            )
            .unwrap()
        };
        assert_eq!(view(90., false).model, Model::Porcelain);
        assert_eq!(view(90., false).halo_progress, Some(0.57));
        assert_eq!(view(49.9, false).model, Model::Capsule);
        assert_eq!(view(90., true).model, Model::Capsule);
        assert_eq!(view(90., true).halo_progress, None);
    }

    #[test]
    fn an_offscreen_dock_preserves_each_skin_in_both_views() {
        let dock = Frame::new([0., 1.2, 2.], [0.8, 0.12], [800., 120.], [0.; 3]);
        let views = eyes(90.);
        let focus = Frame::new([0., 1.5, -1.7], [0.8, 0.55], [800., 550.], [0.; 3]);
        for model in [Model::Dot, Model::Bird, Model::Crystal, Model::Porcelain] {
            let p = present(
                CompanionScene {
                    model,
                    dock,
                    focus: Some(focus),
                    target: None,
                    progress: Some(0.5),
                    fullscreen: false,
                },
                views,
            )
            .unwrap();
            assert_eq!(p.model, model);
            let eye_centre = scale(add(views[0].position, views[1].position), 0.5);
            let docked = present(
                CompanionScene {
                    model,
                    dock,
                    focus: None,
                    target: None,
                    progress: None,
                    fullscreen: false,
                },
                views,
            )
            .unwrap();
            assert!(
                (norm(sub(docked.position, eye_centre)) - norm(sub(dock.position, eye_centre)))
                    .abs()
                    < 1e-4
            );
            for eye in views {
                assert!(in_view(eye, p.position, p.radius_m));
                assert!(!overlaps(eye, focus, p.position, p.radius_m));
            }
        }
    }

    #[test]
    fn bilateral_avoidance_rejects_overlap_and_distance_violation() {
        let dock = Frame::new([0.0, 1.08, -1.72], [0.85, 0.13], [850., 130.], [0.; 3]);
        let mut focus = Frame::new([0.0, 1.45, -1.43], [1.12, 0.72], [1120., 720.], [0.; 3]);
        focus.curve = 2.0;
        let views = eyes(90.);
        let candidate = present(
            CompanionScene {
                model: Model::Bird,
                dock,
                focus: Some(focus),
                target: Some((focus, "2:8")),
                progress: None,
                fullscreen: false,
            },
            views,
        )
        .unwrap();
        assert!(candidate.deictic);
        for eye in views {
            assert!(in_view(eye, candidate.position, BODY_RADIUS));
            assert!(!overlaps(eye, focus, candidate.position, BODY_RADIUS));
            assert!(!in_view(eye, [0.0, 1.6, -0.65], BODY_RADIUS));
            assert!(overlaps(eye, focus, [0.0, 1.45, -1.2], BODY_RADIUS));
        }
    }
}
