//! Aletheia sidecar: gRPC transport, proto conversions, and runtime glue.

mod glue;
pub mod grpc;
mod memory;
pub mod proto;

pub use glue::scaffold_engine;
pub use grpc::{prepare_uds, EventTransport, GrpcTransport, TransportConfig};
pub use memory::{InMemoryCorrelationStore, InMemoryTrustStore};
