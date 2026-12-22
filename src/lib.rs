//! State-based CRDT и детерминированная модель доставки полных снимков.
mod crdt;
mod network;
pub use crdt::{GCounter, OrSet, PNCounter, State, Tag};
pub use network::Cluster;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidNode,
    InvalidSize,
    Overflow,
    ZeroAmount,
    DifferentSizes,
    Disconnected,
    UnknownMessage,
    Codec,
}
pub type Result<T> = std::result::Result<T, Error>;
