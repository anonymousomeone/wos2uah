use vulkano::{buffer::Subbuffer, image::Image};

pub struct Resource {
    pub kind: ResourceKind,
    pub root: bool,
}

pub enum ResourceKind {
    Buffer(Subbuffer<[u8]>),
    Texture(Image),
}