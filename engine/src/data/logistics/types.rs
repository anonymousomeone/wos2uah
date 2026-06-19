use crate::data::parts::types::Filter;
use std::sync::atomic::AtomicU32;
use hecs::Entity;
pub struct SwitchEdge {
    pub switchstate: bool,
    pub owner: Entity,
}

pub struct FilterEdge {
    pub filter: Filter,
    pub owner: Entity,
}

pub struct SorterEdge {
    pub filter: Filter,
    pub amount_per_tick: u32,
    pub owner: Entity,
}

pub struct DiodeEdge {
    pub owner: Entity,
}

pub struct DelayWireEdge {
    pub delay: u32, // ticks
    pub remaining: u32,
    pub side: u8, // X+, X-, Y+, Y-, Z+, Z-, side to emit the signal
    pub owner: Entity,
}

pub struct PortEdge {
    pub portid: u32,
    pub owner: Entity,
}

pub enum HyperEdgeType {
    Switch(SwitchEdge),
    Filter(FilterEdge),
    Sorter(SorterEdge),
    Diode(DiodeEdge),
    DelayWire(DelayWireEdge),
    Port(PortEdge),
}


pub struct Container {
    pub capacity: u32,
    pub amount: AtomicU32,
    pub filter: Filter,
    pub owner: Entity,
}