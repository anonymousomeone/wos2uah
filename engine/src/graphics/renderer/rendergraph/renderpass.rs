use hecs::World;

use super::resource::Resource;

pub struct RenderPass {
    pub reads: Vec<Resource>,
    pub writes: Vec<Resource>,

    // pub callback: dyn Fn(&World),
}