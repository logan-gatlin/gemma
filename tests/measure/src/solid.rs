use crate::{Vec3, cross, dot, length, minus};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

pub type Bits = [u32; 3];

pub struct Vertex {
    pub position: [f32; 3],
    pub normal: Vec3,
    pub uv: [f32; 2],
    pub face: i64,
}

#[derive(Deserialize)]
pub struct Face {
    pub id: i64,
    pub name: String,
    pub size: [f64; 2],
    pub corners: Vec<[f64; 2]>,
    pub neighbors: Vec<Option<Edge>>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
pub struct Edge {
    pub face: i64,
    pub edge: usize,
}

pub struct Solid {
    pub vertices: Vec<Vertex>,
    pub faces: Vec<Face>,
}

pub fn bits<const N: usize>(numbers: [f32; N]) -> [u32; N] {
    numbers.map(|n| (n + 0.).to_bits())
}

impl Vertex {
    pub fn at(&self) -> Vec3 {
        let [x, y, z] = self.position;
        [x.into(), y.into(), z.into()]
    }
}

#[derive(Default)]
pub struct Places(HashMap<(i64, [u32; 2]), Vec<Vec3>>);

impl Places {
    pub fn corner(&self, face: &Face, k: usize) -> &[Vec3] {
        let uv = bits(face.corners[k % face.corners.len()].map(|n| n as f32));
        self.0.get(&(face.id, uv)).map_or(&[], Vec::as_slice)
    }
}

impl Solid {
    pub fn new([position, normal, uv, face]: [&[f32]; 4], faces: Vec<Face>) -> Self {
        let vertices = (0..face.len()).map(|i| Vertex {
            position: [0, 1, 2].map(|k| position[3 * i + k]),
            normal: [0, 1, 2].map(|k| normal[3 * i + k].into()),
            uv: [0, 1].map(|k| uv[2 * i + k]),
            face: face[i] as i64,
        });
        let vertices = vertices.collect();
        Self { vertices, faces }
    }

    pub fn triangles(&self) -> impl Iterator<Item = &[Vertex]> {
        self.vertices.chunks(3)
    }

    pub fn ids(&self) -> Vec<i64> {
        self.faces.iter().map(|face| face.id).collect()
    }

    pub fn face(&self, id: i64) -> &Face {
        self.faces.iter().find(|face| face.id == id).unwrap()
    }

    pub fn places(&self) -> Places {
        let mut places = Places::default();
        for v in &self.vertices {
            places
                .0
                .entry((v.face, bits(v.uv)))
                .or_default()
                .push(v.at());
        }
        places
    }

    pub fn volume(&self) -> f64 {
        self.triangles()
            .map(|t| dot(t[0].at(), cross(t[1].at(), t[2].at())) / 6.)
            .sum()
    }

    pub fn reach(&self) -> f64 {
        let numbers = self.vertices.iter().flat_map(|v| v.at());
        numbers.fold(0., |most, n| n.abs().max(most))
    }

    #[track_caller]
    pub fn check(&self, name: &str, closed: bool, folded: bool) {
        let size = self.reach();
        let mut points: HashMap<Bits, u32> = HashMap::new();
        let mut point = |place| {
            let next = points.len() as u32;
            *points.entry(place).or_insert(next)
        };
        let mut edges = Vec::new();
        let mut sides = Vec::new();
        let places = self.places();
        for t in self.triangles() {
            let [a, b, c] = [&t[0], &t[1], &t[2]];
            assert!(t.iter().all(|v| v.face == a.face), "{name}: two faces");
            let [i, j, k] = [a, b, c].map(|v| point(bits(v.position)));
            for side in [(i, j), (j, k), (k, i)] {
                edges.push(side);
                sides.push((a.face, side));
            }
            let out = cross(minus(b.at(), a.at()), minus(c.at(), a.at()));
            let area = length(out);
            for v in t {
                assert!((length(v.normal) - 1.).abs() < 1e-5, "{name}: {}", v.face);
                let flat = area < 1e-5 * size * size;
                let leans = dot(out, v.normal) < 0.9 * area;
                assert!(
                    folded || flat || !leans,
                    "{name}: a normal of {} leans",
                    v.face
                );
            }
            let [p, q, r] = [a, b, c].map(|v| v.uv.map(f64::from));
            let turn = (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
            assert!(turn > -1e-7, "{name}: {} is mirrored", a.face);
        }
        let mut backs: Vec<_> = edges.iter().map(|(from, to)| (*to, *from)).collect();
        edges.sort_unstable();
        backs.sort_unstable();
        sides.sort_unstable();
        assert_eq!(edges == backs, closed, "{name}");

        let own: BTreeSet<_> = self.vertices.iter().map(|v| v.face).collect();
        let ids: BTreeSet<_> = self.ids().into_iter().collect();
        let names: BTreeSet<_> = self.faces.iter().map(|face| &face.name).collect();
        assert_eq!(own, ids, "{name}");
        let count = self.faces.len();
        assert_eq!([ids.len(), names.len()], [count, count], "{name}");

        let at = |places: &[Vec3]| points[&bits(places[0].map(|n| n as f32))];
        let near = |a: &[Vec3], b: &[Vec3]| {
            (a.iter()).any(|a| b.iter().any(|b| length(minus(*a, *b)) <= 1e-6 * size))
        };
        for face in &self.faces {
            let Face { id, neighbors, .. } = face;
            assert_eq!(face.corners.len(), neighbors.len(), "{name}: {id}");
            for (k, next) in neighbors.iter().enumerate() {
                let start = places.corner(face, k);
                assert!(!start.is_empty(), "{name}: corner {k} of {id} is no vertex");
                let Some(next) = next else {
                    assert!(!closed, "{name}: {id} ends at edge {k}");
                    continue;
                };
                let other = self.face(next.face);
                let back = Edge { face: *id, edge: k };
                assert_eq!(other.neighbors[next.edge], Some(back), "{name}: {id}/{k}");
                let end = places.corner(face, k + 1);
                let [to, from] = [next.edge, next.edge + 1].map(|k| places.corner(other, k));
                assert!(
                    near(start, from) && near(end, to),
                    "{name}: {id}/{k} and {next:?} have other ends"
                );
                assert!(
                    *id >= 0 && next.face >= 0
                        || sides.binary_search(&(*id, (at(start), at(end)))).is_ok(),
                    "{name}: {id}/{k} is not one straight edge"
                );
            }
        }
    }
}
