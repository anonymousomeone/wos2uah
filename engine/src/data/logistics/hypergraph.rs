use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, RwLock};
use super::network::ResourceNetwork;
use super::types::HyperEdgeType;
use crate::data::parts::types::Filter;

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct HGNetId(pub usize);

#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct HGEdgeId(pub usize);

pub struct HyperEdge {
    pub ty: HyperEdgeType,
    pub from: Vec<HGNetId>,
    pub to: Vec<HGNetId>,
}

pub struct HyperGraph {
    nets: Vec<Arc<RwLock<ResourceNetwork>>>,
    edges: Vec<HyperEdge>,
    adj: Vec<Vec<(HGEdgeId, HGNetId)>>, // adjacency: edge id + neighbor
}

#[derive(Copy, Clone, Debug)]
enum Direction {
    Forward,
    Backward,
}

impl HyperGraph {
    pub fn new() -> Self {
        Self {
            nets: Vec::new(),
            edges: Vec::new(),
            adj: Vec::new(),
        }
    }

    pub fn add_network(&mut self, net: ResourceNetwork) -> HGNetId {
        let id = HGNetId(self.nets.len());
        self.nets.push(Arc::new(RwLock::new(net)));
        self.adj.push(Vec::new());
        id
    }

    pub fn add_edge(&mut self, ty: HyperEdgeType, from: Vec<HGNetId>, to: Vec<HGNetId>) -> HGEdgeId {
        let id = HGEdgeId(self.edges.len());
        self.edges.push(HyperEdge { ty, from: from.clone(), to: to.clone() });

        for &u in &from {
            for &v in &to {
                self.adj[u.0].push((id, v));
                self.adj[v.0].push((id, u));
            }
        }
        id
    }

    fn can_traverse(edge: &HyperEdgeType, dir: Direction, f: &Filter) -> bool {
        match edge {
            HyperEdgeType::Switch(e) => e.switchstate,
            HyperEdgeType::Filter(e) => f.is_subset_of(&e.filter),
            HyperEdgeType::Diode(_) => matches!(dir, Direction::Forward),
            HyperEdgeType::DelayWire(_) => unimplemented!(),
            HyperEdgeType::Sorter(_) => unimplemented!(),
            HyperEdgeType::Port(_) => unimplemented!(),
        }
    }

    pub fn push_from_graph(&self, start: HGNetId, amount: u32, filter: Filter) -> (u32, Vec<(HGNetId, u32)>) {
        self.traverse(start, amount, filter, Direction::Forward, |net, amt, f| {
            net.push(amt, f)
        })
    }

    pub fn pull_for_graph(&self, start: HGNetId, amount: u32, filter: Filter) -> (u32, Vec<(HGNetId, u32)>) {
        self.traverse(start, amount, filter, Direction::Backward, |net, amt, f| {
            let (t, _) = net.pull(amt, f);
            t
        })
    }

    fn traverse<F>(&self, start: HGNetId, mut amount: u32, filter: Filter, dir: Direction, mut action: F)
        -> (u32, Vec<(HGNetId, u32)>)
    where
        F: FnMut(&mut ResourceNetwork, u32, &Filter) -> u32
    {
        let mut moved = 0;
        let mut br = Vec::new();
        let mut q = VecDeque::new();
        let mut seen = HashSet::new();

        q.push_back(start);
        seen.insert(start);

        while amount > 0 {
            if let Some(u) = q.pop_front() {
                let stored_here = {
                    let mut g = self.nets[u.0].write().unwrap();
                    action(&mut g, amount, &filter)
                };
                if stored_here > 0 {
                    amount -= stored_here;
                    moved += stored_here;
                    br.push((u, stored_here));
                }
                for &(eid, v) in &self.adj[u.0] {
                    let edge = &self.edges[eid.0];
                    if !Self::can_traverse(&edge.ty, dir, &filter) { continue; }
                    if seen.insert(v) { q.push_back(v); }
                }
            } else {
                break;
            }
        }
        (moved, br)
    }
}



#[cfg(test)]
mod tests {
    use super::*;
    use super::super::network::{ResourceNetwork, LogisticsNode};
    use super::super::types::{Container, SwitchEdge, FilterEdge, DiodeEdge, HyperEdgeType};
    use crate::data::parts::types::{Filter, Tag};
    use hecs::World;
    use std::sync::atomic::AtomicU32;

    fn make_container(amount: u32, capacity: u32, filter: Filter, owner: hecs::Entity) -> Container {
        Container { capacity, amount: AtomicU32::new(amount), filter, owner }
    }

    fn net_with(world: &mut World, amount: u32, capacity: u32, filter: Filter) -> ResourceNetwork {
        let mut net = ResourceNetwork::new();
        let owner = world.spawn(());
        net.graph.add_node(LogisticsNode::Container(make_container(amount, capacity, filter, owner)));
        net.rescan();
        net
    }

    #[test]
    fn push_bfs_switch_open() {
        let mut world = World::new();
        let mut hg = HyperGraph::new();
        let a = hg.add_network(net_with(&mut world, 7, 10, Filter::Tag(Tag::Solid)));
        let b = hg.add_network(net_with(&mut world, 1, 10, Filter::Tag(Tag::Solid)));
        let c = hg.add_network(net_with(&mut world, 5, 30, Filter::Tag(Tag::Fluid)));
        let e = HyperEdgeType::Switch(SwitchEdge { switchstate: true, owner: world.spawn(()) });
        hg.add_edge(e, vec![a], vec![b, c]);

        let (moved, br) = hg.push_from_graph(a, 5, Filter::Tag(Tag::Solid));
        assert_eq!(moved, 5);
        assert_eq!(br, vec![(a, 3), (b, 2)]);

        let ta = hg.nets[a.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        let tb = hg.nets[b.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        let tc = hg.nets[c.0].read().unwrap().total_amount(&Filter::Tag(Tag::Fluid));
        assert_eq!(ta, 10);
        assert_eq!(tb, 3);
        assert_eq!(tc, 5);
    }

    #[test]
    fn push_filter_blocks_traversal() {
        let mut world = World::new();
        let mut hg = HyperGraph::new();
        let a = hg.add_network(net_with(&mut world, 7, 10, Filter::Tag(Tag::Solid)));
        let b = hg.add_network(net_with(&mut world, 1, 10, Filter::Tag(Tag::Solid)));
        let e = HyperEdgeType::Filter(FilterEdge { filter: Filter::Tag(Tag::Fluid), owner: world.spawn(()) });
        hg.add_edge(e, vec![a], vec![b]);

        let (moved, br) = hg.push_from_graph(a, 5, Filter::Tag(Tag::Solid));
        assert_eq!(moved, 3);
        assert_eq!(br, vec![(a, 3)]);

        let ta = hg.nets[a.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        let tb = hg.nets[b.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        assert_eq!(ta, 10);
        assert_eq!(tb, 1);
    }

    #[test]
    fn pull_bfs_switch_open() {
        let mut world = World::new();
        let mut hg = HyperGraph::new();
        let a = hg.add_network(net_with(&mut world, 1, 10, Filter::Tag(Tag::Solid)));
        let b = hg.add_network(net_with(&mut world, 9, 10, Filter::Tag(Tag::Solid)));
        let e = HyperEdgeType::Switch(SwitchEdge { switchstate: true, owner: world.spawn(()) });
        hg.add_edge(e, vec![b], vec![a]);

        let (moved, br) = hg.pull_for_graph(a, 8, Filter::Tag(Tag::Solid));
        assert_eq!(moved, 8);
        assert_eq!(br, vec![(a, 1), (b, 7)]);

        let ta = hg.nets[a.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        let tb = hg.nets[b.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        assert_eq!(ta, 0);
        assert_eq!(tb, 2);
    }

    #[test]
    fn pull_diode_blocks_traversal() {
        let mut world = World::new();
        let mut hg = HyperGraph::new();
        let a = hg.add_network(net_with(&mut world, 1, 10, Filter::Tag(Tag::Solid)));
        let b = hg.add_network(net_with(&mut world, 9, 10, Filter::Tag(Tag::Solid)));
        let e = HyperEdgeType::Diode(DiodeEdge { owner: world.spawn(()) });
        hg.add_edge(e, vec![b], vec![a]);

        let (moved, br) = hg.pull_for_graph(a, 8, Filter::Tag(Tag::Solid));
        assert_eq!(moved, 1);
        assert_eq!(br, vec![(a, 1)]);

        let ta = hg.nets[a.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        let tb = hg.nets[b.0].read().unwrap().total_amount(&Filter::Tag(Tag::Solid));
        assert_eq!(ta, 0);
        assert_eq!(tb, 9);
    }
}
