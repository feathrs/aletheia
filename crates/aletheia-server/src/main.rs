use aletheia_core::{EngineDeps, ModerationEngine};
use aletheia_transport::{prepare_uds, EventTransport, GrpcTransport, TransportConfig};
use clap::Parser;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing::info;

#[derive(Debug, Parser)]
#[command(name = "aletheia-server", about = "Moderation sidecar for chat bots")]
struct Args {
    /// TCP listen address (loopback by default). Disabled when --uds is set.
    #[arg(long, env = "ALETHEIA_ADDR", default_value = "127.0.0.1:50051")]
    addr: SocketAddr,

    /// Unix domain socket path. When set, TCP binding is skipped.
    #[arg(long, env = "ALETHEIA_UDS")]
    uds: Option<PathBuf>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let args = Args::parse();

    let config = if let Some(path) = &args.uds {
        prepare_uds(path)?;
        TransportConfig {
            tcp_addr: None,
            uds_path: Some(path.clone()),
        }
    } else {
        TransportConfig {
            tcp_addr: Some(args.addr),
            uds_path: None,
        }
    };

    let engine = Arc::new(ModerationEngine::new(EngineDeps::scaffold_in_memory()));
    let transport = Arc::new(GrpcTransport::new(config, engine));

    info!("aletheia moderation sidecar ready");
    transport.serve().await
}
