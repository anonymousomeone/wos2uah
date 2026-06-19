use hecs::Entity;
use crate::util::graph::Graph;
use super::types::Container;
use crate::data::parts::types::Filter;
use dashmap::DashMap as HashMap;
use std::sync::atomic::Ordering;
use std::sync::RwLock;

pub enum LogisticsNode {
    TerminalNode(Entity),
    Container(Container),
}

pub struct ResourceNetwork {
    pub graph: Graph<LogisticsNode>,
    pub container_indices: RwLock<Vec<usize>>,
    pub terminal_indices: RwLock<Vec<usize>>,
    pub tallies: HashMap<Filter, u32>,
    pub free_space: HashMap<Filter, u32>,
}

impl ResourceNetwork {
    pub fn new() -> Self {
        ResourceNetwork {
            graph: Graph::new(),
            container_indices: RwLock::new(Vec::new()),
            terminal_indices: RwLock::new(Vec::new()),
            tallies: HashMap::new(),
            free_space: HashMap::new(),
        }
    }

    pub fn rescan(&mut self) {
        {
            let mut ci = self.container_indices.write().unwrap();
            let mut ti = self.terminal_indices.write().unwrap();
            ci.clear();
            ti.clear();
        }
        self.tallies.clear();
        self.free_space.clear();
        let nodes = &*self.graph.nodes_slice();
        for (i, node) in nodes.iter().enumerate() {
            match node {
                LogisticsNode::Container(c) => {
                    self.container_indices.write().unwrap().push(i);
                    let amt = c.amount.load(Ordering::Acquire);
                    let free = c.capacity - amt;
                    let parts = c.filter.part_of();
                    for f in parts {
                        *self.tallies.entry(f).or_insert(0) += amt;
                        *self.free_space.entry(f).or_insert(0) += free;
                    }
                }
                LogisticsNode::TerminalNode(_) => self.terminal_indices.write().unwrap().push(i),
            }
        }
    }

    pub fn containers(&self) -> impl Iterator<Item = &Container> {
        let nodes = &*self.graph.nodes_slice();
        let indices = self.container_indices.read().unwrap().clone();
        indices.into_iter().map(move |i| match &nodes[i] {
            LogisticsNode::Container(c) => c,
            _ => unreachable!(),
        })
    }

    pub fn terminals(&self) -> impl Iterator<Item = Entity> + '_ {
        let nodes = &*self.graph.nodes_slice();
        let indices = self.terminal_indices.read().unwrap().clone();
        indices.into_iter().map(move |i| match nodes[i] {
            LogisticsNode::TerminalNode(e) => e,
            _ => unreachable!(),
        })
    }

    pub fn total_amount(&self, filter: &Filter) -> u32 {
        self.tallies.get(filter).map_or(0, |v| *v)
    }

    pub fn total_free(&self, filter: &Filter) -> u32 {
        self.free_space.get(filter).map_or(0, |v| *v)
    }

    pub fn push(&mut self, amount: u32, filter: &Filter) -> u32 {
        if self.total_free(filter) == 0 {
            let nodes = &*self.graph.nodes_slice();
            let indices = self.container_indices.read().unwrap().clone();
            let any_capacity = indices.iter().any(|&i| match &nodes[i] {
                LogisticsNode::Container(c) => {
                    filter.is_subset_of(&c.filter)
                        && c.amount.load(Ordering::Acquire) < c.capacity
                }
                _ => false,
            });
            if !any_capacity { return 0; }
        }
        let nodes = &*self.graph.nodes_slice();
        let mut remaining = amount;
        let mut stored = 0;
        let indices = self.container_indices.read().unwrap().clone();
        for i in indices {
            if let LogisticsNode::Container(c) = &nodes[i] {
                let added = c.push(remaining, filter);
                if added > 0 {
                    stored += added;
                    remaining -= added;
                    let parts = c.filter.part_of();
                    for f in parts {
                        *self.tallies.entry(f).or_insert(0) += added;
                        *self.free_space.entry(f).or_insert(0) -= added;
                    }
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        stored
    }

    pub fn pull(&mut self, amount: u32, filter: &Filter) -> (u32, Vec<(Filter, u32)>) {
        if self.total_amount(filter) == 0 {
            let nodes = &*self.graph.nodes_slice();
            let indices = self.container_indices.read().unwrap().clone();
            let any_available = indices.iter().any(|&i| match &nodes[i] {
                LogisticsNode::Container(c) => {
                    c.filter.is_subset_of(filter)
                        && c.amount.load(Ordering::Acquire) > 0
                }
                _ => false,
            });
            if !any_available { return (0, Vec::new()); }
        }
        let nodes = &*self.graph.nodes_slice();
        let mut remaining = amount;
        let mut taken = 0;
        let mut result = Vec::new();
        let indices = self.container_indices.read().unwrap().clone();
        for i in indices {
            if let LogisticsNode::Container(c) = &nodes[i] {
                let got = c.pull(remaining, filter);
                if got > 0 {
                    taken += got;
                    remaining -= got;
                    let parts = c.filter.part_of();
                    for f in parts {
                        *self.tallies.entry(f).or_insert(0) -= got;
                        *self.free_space.entry(f).or_insert(0) += got;
                    }
                    result.push((c.filter.clone(), got));
                }
                if remaining == 0 {
                    break;
                }
            }
        }
        (taken, result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use hecs::{Entity, World};
    use std::sync::atomic::{AtomicU32, Ordering};
    use crate::data::parts::types::{Filter, Tag};

    fn make_container(amount: u32, capacity: u32, filter: Filter, owner: Entity) -> Container {
        Container {
            capacity,
            amount: AtomicU32::new(amount),
            filter,
            owner,
        }
    }

    #[test]
    fn rescan_collects_indices_and_tallies() {
        let mut network = ResourceNetwork::new();
        let mut world = World::new();

        let solid_owner = world.spawn(());
        let fluid_owner = world.spawn(());
        let terminal_owner = world.spawn(());

        network.graph.add_node(LogisticsNode::Container(make_container(40, 100, Filter::Tag(Tag::Solid), solid_owner)));
        network.graph.add_node(LogisticsNode::Container(make_container(10, 50, Filter::Tag(Tag::Fluid), fluid_owner)));
        network.graph.add_node(LogisticsNode::TerminalNode(terminal_owner));

        network.rescan();

        assert_eq!(network.container_indices.read().unwrap().len(), 2);
        assert_eq!(network.terminal_indices.read().unwrap().len(), 1);
        assert_eq!(network.total_amount(&Filter::Tag(Tag::Solid)), 40);
        assert_eq!(network.total_amount(&Filter::Tag(Tag::Fluid)), 10);
        assert_eq!(network.total_amount(&Filter::Tag(Tag::Any)), 50);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Solid)), 60);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Fluid)), 40);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Any)), 100);
    }

    #[test]
    fn push_distributes_into_matching_containers() {
        let mut network = ResourceNetwork::new();
        let mut world = World::new();

        let solid_owner_a = world.spawn(());
        let solid_owner_b = world.spawn(());
        let fluid_owner = world.spawn(());

        network.graph.add_node(LogisticsNode::Container(make_container(10, 100, Filter::Tag(Tag::Solid), solid_owner_a)));
        network.graph.add_node(LogisticsNode::Container(make_container(20, 80, Filter::Tag(Tag::Solid), solid_owner_b)));
        network.graph.add_node(LogisticsNode::Container(make_container(5, 30, Filter::Tag(Tag::Fluid), fluid_owner)));

        network.rescan();

        let stored = network.push(120, &Filter::Tag(Tag::Solid));
        assert_eq!(stored, 120);

        assert_eq!(network.total_amount(&Filter::Tag(Tag::Solid)), 150);
        assert_eq!(network.total_amount(&Filter::Tag(Tag::Any)), 155);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Solid)), 30);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Any)), 55);

        let mut solid_amounts = Vec::new();
        let mut fluid_amount = None;
        for container in network.containers() {
            match container.filter {
                Filter::Tag(Tag::Solid) => solid_amounts.push(container.amount.load(Ordering::Acquire)),
                Filter::Tag(Tag::Fluid) => fluid_amount = Some(container.amount.load(Ordering::Acquire)),
                _ => {}
            }
        }
        solid_amounts.sort();
        assert_eq!(solid_amounts, vec![50, 100]);
        assert_eq!(fluid_amount, Some(5));
    }

    #[test]
    fn pull_respects_filters_and_tracks_breakdown() {
        let mut network = ResourceNetwork::new();
        let mut world = World::new();

        let solid_owner_a = world.spawn(());
        let solid_owner_b = world.spawn(());
        let fluid_owner = world.spawn(());

        network.graph.add_node(LogisticsNode::Container(make_container(70, 100, Filter::Tag(Tag::Solid), solid_owner_a)));
        network.graph.add_node(LogisticsNode::Container(make_container(40, 80, Filter::Tag(Tag::Solid), solid_owner_b)));
        network.graph.add_node(LogisticsNode::Container(make_container(25, 50, Filter::Tag(Tag::Fluid), fluid_owner)));

        network.rescan();

        let (taken, breakdown) = network.pull(80, &Filter::Tag(Tag::Solid));
        assert_eq!(taken, 80);
        assert_eq!(breakdown, vec![(Filter::Tag(Tag::Solid), 70), (Filter::Tag(Tag::Solid), 10)]);

        assert_eq!(network.total_amount(&Filter::Tag(Tag::Solid)), 30);
        assert_eq!(network.total_amount(&Filter::Tag(Tag::Any)), 55);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Solid)), 150);
        assert_eq!(network.total_free(&Filter::Tag(Tag::Any)), 175);

        let mut solid_amounts = Vec::new();
        let mut fluid_amount = None;
        for container in network.containers() {
            match container.filter {
                Filter::Tag(Tag::Solid) => solid_amounts.push(container.amount.load(Ordering::Acquire)),
                Filter::Tag(Tag::Fluid) => fluid_amount = Some(container.amount.load(Ordering::Acquire)),
                _ => {}
            }
        }
        solid_amounts.sort();
        assert_eq!(solid_amounts, vec![0, 30]);
        assert_eq!(fluid_amount, Some(25));
    }

    #[test]
    fn push_order_stability_and_split() {
        let mut net = ResourceNetwork::new();
        let mut world = hecs::World::new();
        let a = world.spawn(());
        let b = world.spawn(());

        net.graph.add_node(LogisticsNode::Container(Container{capacity: 10, amount: std::sync::atomic::AtomicU32::new(7), filter: Filter::Tag(Tag::Solid), owner: a}));
        net.graph.add_node(LogisticsNode::Container(Container{capacity: 10, amount: std::sync::atomic::AtomicU32::new(1), filter: Filter::Tag(Tag::Solid), owner: b}));
        net.rescan();
        let stored = net.push(5, &Filter::Tag(Tag::Solid));
        assert_eq!(stored, 5);
        let amounts = net
            .containers()
            .filter(|c| matches!(c.filter, Filter::Tag(Tag::Solid)))
            .map(|c| c.amount.load(std::sync::atomic::Ordering::Acquire))
            .collect::<Vec<_>>();

        assert_eq!(amounts[0], 10);
        assert_eq!(amounts[1], 3);
    }

    #[test]
    fn mixed_tag_item_interactions() {
        let item_id = crate::data::parts::item_registry().register("iron", Tag::Solid);
        let mut net = ResourceNetwork::new();
        let mut world = hecs::World::new();
        let c_owner = world.spawn(());

        net.graph.add_node(LogisticsNode::Container(Container{capacity: 100, amount: std::sync::atomic::AtomicU32::new(0), filter: Filter::Item(item_id), owner: c_owner}));
        net.rescan();

        let pushed = net.push(10, &Filter::Tag(Tag::Solid));
        assert_eq!(pushed, 10);
        assert_eq!(net.total_amount(&Filter::Item(item_id)), 10);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Solid)), 10);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Any)), 10);

        let (taken_item, br_item) = net.pull(6, &Filter::Item(item_id));
        assert_eq!(taken_item, 6);
        assert_eq!(br_item, vec![(Filter::Item(item_id), 6)]);

        assert_eq!(net.total_amount(&Filter::Item(item_id)), 4);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Solid)), 4);

        let (taken_tag, _) = net.pull(10, &Filter::Tag(Tag::Solid));
        assert_eq!(taken_tag, 4);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Any)), 0);
    }

    #[test]
    fn multiple_part_contributions_any_and_tags() {

        let mut net = ResourceNetwork::new();
        let mut world = hecs::World::new();
        let so = world.spawn(());
        let fo = world.spawn(());
        net.graph.add_node(LogisticsNode::Container(Container{capacity: 100, amount: std::sync::atomic::AtomicU32::new(30), filter: Filter::Tag(Tag::Solid), owner: so}));
        net.graph.add_node(LogisticsNode::Container(Container{capacity: 50, amount: std::sync::atomic::AtomicU32::new(20), filter: Filter::Tag(Tag::Fluid), owner: fo}));
        net.rescan();
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Solid)), 30);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Fluid)), 20);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Any)), 50);

        let _ = net.push(10, &Filter::Tag(Tag::Solid));
        let _ = net.push(5, &Filter::Tag(Tag::Fluid));
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Any)), 65);
    }

    #[test]
    fn terminal_only_networks_are_noop() {
        let mut net = ResourceNetwork::new();
        let mut world = hecs::World::new();
        let t1 = world.spawn(());
        let t2 = world.spawn(());
        net.graph.add_node(LogisticsNode::TerminalNode(t1));
        net.graph.add_node(LogisticsNode::TerminalNode(t2));
        net.rescan();
        assert_eq!(net.container_indices.read().unwrap().len(), 0);
        assert_eq!(net.terminal_indices.read().unwrap().len(), 2);
        assert_eq!(net.total_amount(&Filter::Tag(Tag::Any)), 0);
        assert_eq!(net.total_free(&Filter::Tag(Tag::Any)), 0);
        assert_eq!(net.push(100, &Filter::Tag(Tag::Any)), 0);
        let (taken, br) = net.pull(50, &Filter::Tag(Tag::Any));
        assert_eq!(taken, 0);
        assert!(br.is_empty());
    }
}
