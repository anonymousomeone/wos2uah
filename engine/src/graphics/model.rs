use tobj::LoadOptions;

use super::renderer::vertex::Normal;
use super::renderer::vertex::Position;
use super::renderer::vertex::TexCoord;
use super::renderer::vertex::Tangent;

pub struct Model {
    pub positions: Vec<Position>,
    pub normals: Vec<Normal>,
    pub texcoords: Vec<TexCoord>,
    pub indices: Vec<u32>,
}

#[derive(Debug)]
pub enum ModelError {
    LoadError(String),
    NoModels,
}

impl Model {
    /// Loads model from wavefront (.obj) file
    pub fn from_file(path: &str) -> Result<Model, ModelError> {
        let loadconfigs = LoadOptions {
            single_index: false,
            triangulate: true,
            ignore_points: true,
            ignore_lines: true,
        };

        // TODO: implement own obj loader
        let (model, _material) =
            tobj::load_obj(path, &loadconfigs).map_err(|e| ModelError::LoadError(e.to_string()))?;

        let model = model.get(0).ok_or(ModelError::NoModels)?.to_owned();

        // println!("{:#?}", material);
        // Do whatever you want
        let positions = to_positions(model.mesh.positions, &model.mesh.indices);
        let texcoords = to_texcoords(model.mesh.texcoords, &model.mesh.texcoord_indices);
        let indices = model.mesh.indices;

        Ok(Model {
            positions: positions.clone(),
            normals: to_normals(model.mesh.normals, &model.mesh.normal_indices),
            texcoords: texcoords.clone(),
            indices,
        })
    }
    pub fn from_bytes(bytes: &[u8]) -> Result<Model, ModelError> {
        let loadconfigs = LoadOptions {
            single_index: false,
            triangulate: true,
            ignore_points: true,
            ignore_lines: true,
        };

        let cursor = std::io::Cursor::new(bytes);
        let (model, _material) = tobj::load_obj_buf(&mut cursor.clone(), &loadconfigs, |_| {
            Ok((Vec::new(), ahash::AHashMap::new()))
        })
        .map_err(|e| ModelError::LoadError(e.to_string()))?;
        let model = model.get(0).ok_or(ModelError::NoModels)?.to_owned();

        let positions = to_positions(model.mesh.positions, &model.mesh.indices);
        let texcoords = to_texcoords(model.mesh.texcoords, &model.mesh.texcoord_indices);
        let indices = model.mesh.indices;

        Ok(Model {
            positions: positions.clone(),
            normals: to_normals(model.mesh.normals, &model.mesh.normal_indices),
            texcoords: texcoords.clone(),
            indices,
        })
    }

    /// Generate tangents on demand
    pub fn tangents(&self) -> Vec<Tangent> {
        to_tangents(&self.positions, &self.texcoords, &self.indices)
    }
}
/// Gets vertex positions from model
fn to_positions(verticies: Vec<f32>, vertex_indicies: &Vec<u32>) -> Vec<Position> {
    let mut nvec: Vec<Position> = Vec::with_capacity(verticies.len());

    for index in vertex_indicies {
        let pos = Position {
            position: [
                verticies[(3 * index + 0) as usize],
                verticies[(3 * index + 1) as usize],
                verticies[(3 * index + 2) as usize],
                1.0,
            ],
        };
        nvec.push(pos);
    }

    return nvec;
}
/// Gets normals from model
fn to_normals(normals: Vec<f32>, normal_indicies: &Vec<u32>) -> Vec<Normal> {
    let mut nvec: Vec<Normal> = Vec::with_capacity(normals.len());

    for index in normal_indicies {
        let pos = Normal {
            normal: [
                normals[(3 * index + 0) as usize],
                normals[(3 * index + 1) as usize],
                normals[(3 * index + 2) as usize],
                1.0,
            ],
        };
        nvec.push(pos);
    }

    return nvec;
}
/// Gets texture coordinates from model
fn to_texcoords(texcoords: Vec<f32>, texcoord_indices: &Vec<u32>) -> Vec<TexCoord> {
    let mut nvec: Vec<TexCoord> = Vec::with_capacity(texcoords.len());

    for index in texcoord_indices {
        let pos = TexCoord {
            texcoord: [
                texcoords[(2 * index + 0) as usize],
                texcoords[(2 * index + 1) as usize],
            ],
        };
        nvec.push(pos);
    }

    return nvec;
}
/// Calculates tangents for the model
fn to_tangents(positions: &Vec<Position>, texcoords: &Vec<TexCoord>, indices: &Vec<u32>) -> Vec<Tangent> {
    let mut tan1 = vec![[0.0f32; 3]; positions.len()];
    let mut tan2 = vec![[0.0f32; 3]; positions.len()];
    let mut tangents = vec![Tangent { tangent: [1.0, 0.0, 0.0, 1.0] }; positions.len()];

    for tri in indices.chunks(3) {
        if tri.len() < 3 { continue; }
        let i0 = tri[0] as usize;
        let i1 = tri[1] as usize;
        let i2 = tri[2] as usize;
        let p0 = positions[i0].position;
        let p1 = positions[i1].position;
        let p2 = positions[i2].position;
        let uv0 = texcoords[i0].texcoord;
        let uv1 = texcoords[i1].texcoord;
        let uv2 = texcoords[i2].texcoord;
        let edge1 = [p1[0] - p0[0], p1[1] - p0[1], p1[2] - p0[2]];
        let edge2 = [p2[0] - p0[0], p2[1] - p0[1], p2[2] - p0[2]];
        let delta_uv1 = [uv1[0] - uv0[0], uv1[1] - uv0[1]];
        let delta_uv2 = [uv2[0] - uv0[0], uv2[1] - uv0[1]];
        let r = delta_uv1[0] * delta_uv2[1] - delta_uv2[0] * delta_uv1[1];
        let f = if r.abs() < 1e-6 { 1.0 } else { 1.0 / r };
        let sdir = [
            f * (delta_uv2[1] * edge1[0] - delta_uv1[1] * edge2[0]),
            f * (delta_uv2[1] * edge1[1] - delta_uv1[1] * edge2[1]),
            f * (delta_uv2[1] * edge1[2] - delta_uv1[1] * edge2[2]),
        ];
        let tdir = [
            f * (-delta_uv2[0] * edge1[0] + delta_uv1[0] * edge2[0]),
            f * (-delta_uv2[0] * edge1[1] + delta_uv1[0] * edge2[1]),
            f * (-delta_uv2[0] * edge1[2] + delta_uv1[0] * edge2[2]),
        ];
        for &i in &[i0, i1, i2] {
            tan1[i][0] += sdir[0]; tan1[i][1] += sdir[1]; tan1[i][2] += sdir[2];
            tan2[i][0] += tdir[0]; tan2[i][1] += tdir[1]; tan2[i][2] += tdir[2];
        }
    }
    for i in 0..positions.len() {
        let t = tan1[i];
        let len = (t[0]*t[0] + t[1]*t[1] + t[2]*t[2]).sqrt();
        let tangent = if len > 1e-6 {
            [t[0]/len, t[1]/len, t[2]/len, 1.0]
        } else {
            [1.0, 0.0, 0.0, 1.0]
        };
        tangents[i] = Tangent { tangent };
    }
    tangents
}
