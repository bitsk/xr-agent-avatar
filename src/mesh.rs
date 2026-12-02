// SPDX-License-Identifier: GPL-3.0-or-later
//! Built-in low-poly optical skins. Models share one normalized bounding
//! sphere so the same spatial clearance applies during a live skin switch.
use crate::Model;
use hyperspace_scene::spatial::{add, cross, dot, scale, sub};
use std::f32::consts::TAU;

pub fn opacity(model: Model) -> f32 {
    match model {
        Model::Crystal => 0.86,
        Model::Dot => 0.62,
        Model::Capsule => 0.72,
        _ => 1.0,
    }
}

/// Analytic bounds and material of one original porcelain mesh component.
#[derive(Clone, Copy)]
pub struct Ellipsoid {
    pub center: [f32; 3],
    pub axes: [f32; 3],
    pub glaze: f32,
}

impl Ellipsoid {
    pub fn vertices(self) -> Vec<[f32; 7]> {
        let mut vertices = Vec::new();
        ellipsoid(&mut vertices, self.center, self.axes, self.glaze);
        vertices
    }
}

pub const PORCELAIN_PARTS: [Ellipsoid; 6] = [
    Ellipsoid {
        center: [0., -0.19, 0.],
        axes: [0.34, 0.38, 0.27],
        glaze: 0.65,
    },
    Ellipsoid {
        center: [0., 0.22, 0.035],
        axes: [0.41, 0.36, 0.31],
        glaze: 0.72,
    },
    Ellipsoid {
        center: [-0.23, 0.52, -0.02],
        axes: [0.125, 0.20, 0.11],
        glaze: 0.74,
    },
    Ellipsoid {
        center: [-0.17, 0.25, 0.306],
        axes: [0.045, 0.052, 0.025],
        glaze: -1.0,
    },
    Ellipsoid {
        center: [0.23, 0.52, -0.02],
        axes: [0.125, 0.20, 0.11],
        glaze: 0.74,
    },
    Ellipsoid {
        center: [0.17, 0.25, 0.306],
        axes: [0.045, 0.052, 0.025],
        glaze: -1.0,
    },
];

/// Smooth components use the same centres, axes and glazes in raster meshes
/// and in the direct optical pass's analytic intersections.
const BIRD_EYES: [Ellipsoid; 2] = [
    Ellipsoid {
        center: [-0.062, 0.28, 0.34],
        axes: [0.029, 0.033, 0.026],
        glaze: -1.,
    },
    Ellipsoid {
        center: [0.062, 0.28, 0.34],
        axes: [0.029, 0.033, 0.026],
        glaze: -1.,
    },
];
const DOT: Ellipsoid = Ellipsoid {
    center: [0.; 3],
    axes: [0.90, 0.24, 0.16],
    glaze: 0.10,
};
const CAPSULE: Ellipsoid = Ellipsoid {
    center: [0.; 3],
    axes: [0.98, 0.35, 0.18],
    glaze: 0.25,
};

pub fn ellipsoids(model: Model) -> &'static [Ellipsoid] {
    match model {
        Model::Porcelain => &PORCELAIN_PARTS,
        Model::Bird => &BIRD_EYES,
        Model::Dot => std::slice::from_ref(&DOT),
        Model::Capsule => std::slice::from_ref(&CAPSULE),
        _ => &[],
    }
}

pub const HALO_SECTORS: usize = 64;
pub const HALO_INNER_RADIUS: f32 = 0.94;
pub const HALO_OUTER_RADIUS: f32 = 0.99;
pub const HALO_PLANE_Z: f32 = -0.09;

pub fn facets(model: Model) -> Vec<[f32; 7]> {
    let mut mesh = Vec::new();
    match model {
        Model::Crystal => crystal(&mut mesh),
        Model::Bird => bird(&mut mesh),
        _ => {}
    }
    mesh
}

pub fn vertices(model: Model) -> Vec<[f32; 7]> {
    let mut mesh = facets(model);
    for part in ellipsoids(model) {
        ellipsoid(&mut mesh, part.center, part.axes, part.glaze);
    }
    if model == Model::Halo {
        for sector in 0..HALO_SECTORS {
            let ring = |boundary, radius| {
                let (sin, cos) = (boundary as f32 * TAU / HALO_SECTORS as f32).sin_cos();
                [sin * radius, cos * radius, HALO_PLANE_Z]
            };
            let start = sector as f32 / HALO_SECTORS as f32;
            let end = (sector + 1) as f32 / HALO_SECTORS as f32;
            let a = ring(sector, HALO_INNER_RADIUS);
            let b = ring(sector + 1, HALO_INNER_RADIUS);
            let c = ring(sector + 1, HALO_OUTER_RADIUS);
            let d = ring(sector, HALO_OUTER_RADIUS);
            for (p, progress) in [
                (a, start),
                (b, end),
                (c, end),
                (a, start),
                (c, end),
                (d, start),
            ] {
                mesh.push([p[0], p[1], p[2], 0., 0., 1., progress]);
            }
        }
    }
    mesh
}

fn triangle(mesh: &mut Vec<[f32; 7]>, mut points: [[f32; 3]; 3], outward: [f32; 3], glaze: f32) {
    let mut normal = cross(sub(points[1], points[0]), sub(points[2], points[0]));
    if dot(normal, outward) < 0.0 {
        points.swap(1, 2);
        normal = scale(normal, -1.0);
    }
    let length = dot(normal, normal).sqrt();
    if length > 1e-6 {
        for [x, y, z] in points {
            mesh.push([
                x,
                y,
                z,
                normal[0] / length,
                normal[1] / length,
                normal[2] / length,
                glaze,
            ]);
        }
    }
}

fn polyhedron(
    mesh: &mut Vec<[f32; 7]>,
    points: &[[f32; 3]],
    faces: &[[usize; 3]],
    center: [f32; 3],
    glaze: f32,
) {
    for [a, b, c] in faces {
        let outward = sub(
            scale(add(add(points[*a], points[*b]), points[*c]), 1.0 / 3.0),
            center,
        );
        triangle(mesh, [points[*a], points[*b], points[*c]], outward, glaze);
    }
}

fn crystal(mesh: &mut Vec<[f32; 7]>) {
    let top = [0.0, 0.92, 0.0];
    let base = [0.0, -0.86, 0.0];
    let belt = |i: usize, height: f32, radius: f32, phase: f32| {
        let (sin, cos) = (i as f32 * TAU / 6.0 + phase).sin_cos();
        [cos * radius, height, sin * radius]
    };
    for i in 0..6 {
        let a = belt(i, 0.27, 0.72, 0.0);
        let b = belt(i + 1, 0.27, 0.72, 0.0);
        let c = belt(i, -0.27, 0.71, TAU / 12.0);
        let d = belt(i + 1, -0.27, 0.71, TAU / 12.0);
        polyhedron(
            mesh,
            &[top, a, b, c, d, base],
            &[[0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4]],
            [0.; 3],
            0.24,
        );
    }
}

fn bird(mesh: &mut Vec<[f32; 7]>) {
    let breast = [0., -0.27, 0.38];
    let crown = [0., 0.41, 0.24];
    let tail = [0., 0.10, -0.64];
    let saddle = [0., 0.16, -0.17];
    for side in [-1., 1.] {
        let shoulder = [0.24 * side, 0.05, 0.07];
        let keel = [0.13 * side, -0.17, -0.17];
        let wing = [0.82 * side, 0.31, -0.24];
        let facet = [0.47 * side, 0.13, -0.39];
        polyhedron(
            mesh,
            &[breast, crown, shoulder, keel, tail, saddle],
            &[
                [0, 1, 2],
                [0, 2, 3],
                [2, 1, 5],
                [2, 5, 4],
                [3, 2, 4],
                [0, 3, 4],
            ],
            [0., -0.02, -0.17],
            0.43,
        );
        polyhedron(
            mesh,
            &[shoulder, saddle, wing, facet],
            &[[0, 1, 2], [0, 2, 3], [0, 3, 1], [1, 3, 2]],
            [0.39 * side, 0.14, -0.17],
            0.56,
        );
    }
    polyhedron(
        mesh,
        &[
            [0., 0.33, 0.48],
            [0.075, 0.27, 0.31],
            [-0.075, 0.27, 0.31],
            [0., 0.17, 0.33],
        ],
        &[[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]],
        [0., 0.27, 0.36],
        0.12,
    );
}

fn ellipsoid(mesh: &mut Vec<[f32; 7]>, center: [f32; 3], axes: [f32; 3], glaze: f32) {
    const SLICES: usize = 12;
    const RINGS: usize = 6;
    let first = mesh.len();
    let point = |slice: usize, ring: usize| {
        let azimuth = TAU * slice as f32 / SLICES as f32;
        let latitude = std::f32::consts::PI * ring as f32 / RINGS as f32;
        add(
            center,
            [
                axes[0] * latitude.sin() * azimuth.cos(),
                axes[1] * latitude.cos(),
                axes[2] * latitude.sin() * azimuth.sin(),
            ],
        )
    };
    for ring in 0..RINGS {
        for slice in 0..SLICES {
            let a = point(slice, ring);
            let b = point(slice + 1, ring);
            let c = point(slice + 1, ring + 1);
            let d = point(slice, ring + 1);
            for (points, quadrant) in [([a, b, c], b), ([a, c, d], d)] {
                triangle(mesh, points, sub(quadrant, center), glaze);
            }
        }
    }
    if glaze >= 0.0 {
        for v in &mut mesh[first..] {
            let normal = std::array::from_fn::<_, 3, _>(|axis| {
                (v[axis] - center[axis]) / axes[axis].powi(2)
            });
            let length = dot(normal, normal).sqrt();
            if length > 1.0 {
                v[3..6].copy_from_slice(&scale(normal, length.recip()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_bounds_enclose_the_original_porcelain_and_halo_faces() {
        for part in PORCELAIN_PARTS {
            for vertex in part.vertices() {
                let p = std::array::from_fn(|i| (vertex[i] - part.center[i]) / part.axes[i]);
                assert!(dot(p, p) <= 1.0 + 1e-6);
            }
        }
        let halo = vertices(Model::Halo);
        assert_eq!(halo.len(), 6 * HALO_SECTORS);
        for (i, pair) in halo.chunks_exact(6).enumerate() {
            assert_eq!(pair[0], pair[3]);
            assert_eq!(pair[2], pair[4]);
            for (j, point) in pair.iter().enumerate() {
                assert_eq!(point[2], HALO_PLANE_Z);
                let start = j == 0 || j == 3 || j == 5;
                let radius = if j == 0 || j == 1 || j == 3 {
                    HALO_INNER_RADIUS
                } else {
                    HALO_OUTER_RADIUS
                };
                assert_eq!(
                    point[6],
                    (i + usize::from(!start)) as f32 / HALO_SECTORS as f32
                );
                assert!((point[0].hypot(point[1]) - radius).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn all_builtin_vertices_fit_the_collision_volume() {
        for model in Model::ALL {
            let vertices = vertices(model);
            assert!(!vertices.is_empty() && vertices.len().is_multiple_of(3));
            assert!(vertices.len() < 12_000 * 3);
            for [x, y, z, a, b, c, _] in vertices {
                assert!(x * x + y * y + z * z <= 1.0);
                assert!((a * a + b * b + c * c - 1.0).abs() < 1e-5);
            }
        }
    }
}
