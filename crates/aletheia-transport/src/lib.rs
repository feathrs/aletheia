//! Transport abstractions and gRPC server implementation.

use aletheia_core::ModerationEngine;
use aletheia_proto::{
    event_from_proto, moderation_service_server::ModerationService as GrpcModerationService,
    moderation_service_server::ModerationServiceServer, verdict_to_proto, Ack, HealthRequest,
    HealthResponse, ModerationRequest, ModerationResponse,
};
use aletheia_types::ModerationEvent;
use async_trait::async_trait;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::Server;
use tonic::{Request, Response, Status, Streaming};
use tracing::{error, info, warn};

/// Abstraction over ingress transports (gRPC today; WebSocket/UDS later).
#[async_trait]
pub trait EventTransport: Send + Sync {
    async fn serve(self: Arc<Self>) -> anyhow::Result<()>;
}

pub struct TransportConfig {
    pub tcp_addr: Option<SocketAddr>,
    pub uds_path: Option<std::path::PathBuf>,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            tcp_addr: Some(SocketAddr::from(([127, 0, 0, 1], 50051))),
            uds_path: None,
        }
    }
}

pub struct GrpcTransport {
    config: TransportConfig,
    engine: Arc<ModerationEngine>,
}

impl GrpcTransport {
    pub fn new(config: TransportConfig, engine: Arc<ModerationEngine>) -> Self {
        Self { config, engine }
    }
}

#[async_trait]
impl EventTransport for GrpcTransport {
    async fn serve(self: Arc<Self>) -> anyhow::Result<()> {
        let service = GrpcModerationServiceImpl {
            engine: self.engine.clone(),
        };

        let server = Server::builder().add_service(ModerationServiceServer::new(service));

        if let Some(path) = &self.config.uds_path {
            info!(path = %path.display(), "starting gRPC server on unix domain socket");
            let listener = tokio::net::UnixListener::bind(path)?;
            let incoming = tokio_stream::wrappers::UnixListenerStream::new(listener);
            server.serve_with_incoming(incoming).await?;
        } else if let Some(addr) = self.config.tcp_addr {
            info!(%addr, "starting gRPC server on tcp");
            server.serve(addr).await?;
        } else {
            anyhow::bail!("no transport endpoint configured");
        }

        Ok(())
    }
}

pub struct GrpcModerationServiceImpl {
    engine: Arc<ModerationEngine>,
}

#[tonic::async_trait]
impl GrpcModerationService for GrpcModerationServiceImpl {
    type ModerateStream = ReceiverStream<Result<ModerationResponse, Status>>;

    async fn moderate(
        &self,
        request: Request<Streaming<ModerationRequest>>,
    ) -> Result<Response<Self::ModerateStream>, Status> {
        let mut inbound = request.into_inner();
        let (tx, rx) = tokio::sync::mpsc::channel(128);
        let engine = self.engine.clone();

        tokio::spawn(async move {
            while let Some(msg) = inbound.message().await.transpose() {
                match msg {
                    Ok(req) => handle_request(&engine, &tx, req).await,
                    Err(err) => {
                        error!(error = %err, "stream read error");
                        break;
                    }
                }
            }
        });

        Ok(Response::new(ReceiverStream::new(rx)))
    }

    async fn health(
        &self,
        _request: Request<HealthRequest>,
    ) -> Result<Response<HealthResponse>, Status> {
        Ok(Response::new(HealthResponse {
            ready: true,
            version: env!("CARGO_PKG_VERSION").into(),
        }))
    }
}

async fn handle_request(
    engine: &ModerationEngine,
    tx: &tokio::sync::mpsc::Sender<Result<ModerationResponse, Status>>,
    req: ModerationRequest,
) {
    use aletheia_proto::moderation_request::Payload;

    match req.payload {
        Some(Payload::Submit(submit)) => {
            let Some(proto_event) = submit.event else {
                warn!("submit without event");
                return;
            };
            let event: ModerationEvent = event_from_proto(&proto_event);
            match engine.moderate(event).await {
                Ok(verdict) => {
                    let _ = tx
                        .send(Ok(ModerationResponse {
                            payload: Some(aletheia_proto::moderation_response::Payload::Verdict(
                                verdict_to_proto(&verdict),
                            )),
                        }))
                        .await;
                }
                Err(err) => {
                    error!(error = %err, "moderation failed");
                    let _ = tx.send(Err(Status::internal(err.to_string()))).await;
                }
            }
        }
        Some(Payload::Configure(cfg)) => {
            let _ = tx
                .send(Ok(ModerationResponse {
                    payload: Some(aletheia_proto::moderation_response::Payload::Ack(Ack {
                        reference: cfg.session_id,
                        message: "session configured".into(),
                    })),
                }))
                .await;
        }
        None => warn!("empty moderation request"),
    }
}

/// Helper for binding a UDS path, removing stale socket files first.
pub fn prepare_uds(path: &Path) -> std::io::Result<()> {
    if path.exists() {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
