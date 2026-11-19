//! Remote Procedure Call (RPC) protocol, framing, and hosted/native endpoints.

pub mod rpc_common;
pub mod rpc_common_generated;
/// Framing, escaping and the CBOR payload shared by both RPC halves.
pub mod rpc_wire;

#[cfg(feature = "hosted")]
pub mod hosted;
#[cfg(not(feature = "hosted"))]
pub mod native;

cfg_if::cfg_if! {
    if #[cfg(feature = "hosted")] {
        pub use hosted::{rpc_host, rpc_host_generated};
    } else {
        pub use native::{rpc_target, rpc_target_generated, rpc_target_impl};
    }
}
