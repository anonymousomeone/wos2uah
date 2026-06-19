use super::renderpass::RenderPass;

pub struct RenderGraph {
    renderpasses: Vec<RenderPass>,
}

impl RenderGraph {
    pub fn new() -> RenderGraph {
        RenderGraph { 
            renderpasses: Vec::new(),
        }
    }
}