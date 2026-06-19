pub(crate) mod transceive;
pub(crate) mod quinn_helpers;

mod wrapped_stream;
pub use wrapped_stream::WrappedStream;

mod events;
mod messages;
pub mod packet {
    // Not a packets themselves, just used inside of packet(s)
    derive_packet! {
        #[derive(Eq, Hash, PartialEq, Copy)]
        pub struct ClientId(pub u32);
    }

    use crate::derive_packet;

    pub use super::events::*;
    pub use super::messages::*;
}

use std::{fmt::Debug, hash::Hash};
use serde::{Serialize, Deserialize};

#[allow(unused_imports)]
pub(crate) use quinn_helpers::{make_client_endpoint, make_server_endpoint};

// Stuff to make defining the traits for packets easier
// https://stackoverflow.com/questions/56450533/is-there-a-way-to-alias-multiple-derives-as-a-single-one

/// Macro that automatically derives correct things for a packet
/// ```
/// use engine::derive_packet;
/// derive_packet! {
///     pub enum MyPacket {
///         VariantA,
///         VariantB,
///     }
/// }
/// ```
/// It supports multiple as well
/// ```
/// use engine::derive_packet;
/// derive_packet! {
///     pub enum MyPacket {
///         VariantA,
///         VariantB,
///     }
///     pub struct MyStruct {
///         big: Vec<u64>,
///         name: String,
///     }
/// }
/// ```
#[macro_export]
macro_rules! derive_packet {
    ($i:item) => {
        #[derive(serde::Serialize, serde::Deserialize, Clone, std::fmt::Debug)]
        $i
    };
    ($i:item $($more:item)+) => {
        derive_packet! { $i }
        derive_packet! { $($more)+ }
    };
}

/// Trait that encompass all thing a packet needs to be able to do
// https://stackoverflow.com/questions/26983355/is-there-a-way-to-combine-multiple-traits-in-order-to-define-a-new-trait
//                     serde:Serialize            serde::Deserialize      Send(in channels)    Sync (no fucking clue)
pub trait ValidPacket:             Serialize + for<'a> Deserialize<'a> + Send + Sync + Clone + Debug + 'static {}
impl<T> ValidPacket for T where T: Serialize + for<'a> Deserialize<'a> + Send + Sync + Clone + Debug + 'static {}

// Trait for objects that can work as stream types
// Inherits from ValidPacket because these need to be sent across the network boundary
pub trait ValidStreamType:                ValidPacket + Copy + Eq + Hash + 'static {}
impl<T2> ValidStreamType for T2 where T2: ValidPacket + Copy + Eq + Hash + 'static {}

#[macro_export]
macro_rules! derive_stream_type {
    ($i:item) => {
        #[derive(serde::Serialize, serde::Deserialize, Clone, std::marker::Copy, std::fmt::Debug, PartialEq, Eq, std::hash::Hash)]
        $i
    };
    ($i:item $($more:item)+) => {
        derive_packet! { $i }
        derive_packet! { $($more)+ }
    };
}