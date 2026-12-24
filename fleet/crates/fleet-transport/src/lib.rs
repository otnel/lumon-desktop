//! Transport abstraction for a Fleet Node.
//!
//! The node always serves HTTP/WebSocket on its local listener. Exposure is a
//! separate concern:
//!
//! - [`DirectTransport`] — public HTTPS reverse proxy / port forward managed by
//!   the operator. The node trusts neither loopback nor proxy headers for auth.
//! - [`OpenTunnelTransport`] — optional blind TLS tunnel through
//!   [`opentunnel`](https://github.com/anomalyco/opentunnel). TLS terminates in
//!   this process, so the relay never sees Fleet plaintext or the TLS key. A
//!   route hostname is not authentication; Courier and admin auth still come
//!   from JWS/DPoP and the admin bearer token.
//!
//! OpenTunnel is never required. If it is not configured or fails to start,
//! the node can keep serving on its direct listener.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use opentunnel::{Client, Event, ProxyProtocol, Route, State as TunnelState, Tunnel};
use tokio::sync::broadcast;

pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportError {
    InvalidTarget(String),
    OpenTunnel(String),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTarget(message) => write!(f, "{message}"),
            Self::OpenTunnel(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for TransportError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportState {
    Stopped,
    Starting,
    Ready,
    Reconnecting,
    Error,
}

impl TransportState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stopped => "Detenido",
            Self::Starting => "Iniciando",
            Self::Ready => "Listo",
            Self::Reconnecting => "Reconectando",
            Self::Error => "Error",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransportStatus {
    pub state: TransportState,
    pub endpoint: Option<String>,
    pub hostname: Option<String>,
    pub last_error: Option<String>,
}

impl TransportStatus {
    fn stopped() -> Self {
        Self {
            state: TransportState::Stopped,
            endpoint: None,
            hostname: None,
            last_error: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransportEvent {
    Connecting,
    Ready { endpoint: String },
    Reconnecting { attempt: u32 },
    Disconnected { reason: String },
    Stopped,
}

/// Provider lifecycle used by the node supervisor (start, stop, status,
/// endpoint, hostname rotation and events). Implementations must stay
/// object-safe: futures are boxed.
pub trait TransportProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn start(&self) -> BoxFuture<Result<TransportStatus, TransportError>>;
    fn stop(&self) -> BoxFuture<Result<(), TransportError>>;
    fn status(&self) -> TransportStatus;
    fn endpoint(&self) -> Option<String>;
    fn rotate(&self) -> BoxFuture<Result<TransportStatus, TransportError>>;
    fn events(&self) -> broadcast::Receiver<TransportEvent>;
}

/// Direct listener with an operator-managed public origin. No background task.
pub struct DirectTransport {
    public_url: Option<String>,
    status: Arc<Mutex<TransportStatus>>,
    events: broadcast::Sender<TransportEvent>,
}

impl DirectTransport {
    pub fn new(public_url: Option<String>) -> Self {
        let (events, _) = broadcast::channel(16);
        Self {
            public_url: public_url.map(|url| url.trim_end_matches('/').to_string()),
            status: Arc::new(Mutex::new(TransportStatus::stopped())),
            events,
        }
    }
}

impl TransportProvider for DirectTransport {
    fn name(&self) -> &'static str {
        "direct"
    }

    fn start(&self) -> BoxFuture<Result<TransportStatus, TransportError>> {
        let status = Arc::clone(&self.status);
        let public_url = self.public_url.clone();
        let events = self.events.clone();
        Box::pin(async move {
            let next = TransportStatus {
                state: TransportState::Ready,
                endpoint: public_url.clone(),
                hostname: public_url.as_deref().map(host_of),
                last_error: None,
            };
            *status.lock().unwrap_or_else(|e| e.into_inner()) = next.clone();
            if let Some(endpoint) = public_url {
                let _ = events.send(TransportEvent::Ready { endpoint });
            }
            Ok(next)
        })
    }

    fn stop(&self) -> BoxFuture<Result<(), TransportError>> {
        let status = Arc::clone(&self.status);
        let events = self.events.clone();
        Box::pin(async move {
            *status.lock().unwrap_or_else(|e| e.into_inner()) = TransportStatus::stopped();
            let _ = events.send(TransportEvent::Stopped);
            Ok(())
        })
    }

    fn status(&self) -> TransportStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn endpoint(&self) -> Option<String> {
        self.status().endpoint
    }

    fn rotate(&self) -> BoxFuture<Result<TransportStatus, TransportError>> {
        self.start()
    }

    fn events(&self) -> broadcast::Receiver<TransportEvent> {
        self.events.subscribe()
    }
}

/// OpenTunnel blind-TLS provider. The tunnel targets the local Fleet listener;
/// the public endpoint is `https://<route>.<tunnel-hostname>`.
pub struct OpenTunnelTransport {
    profile: String,
    route: String,
    target: String,
    proxy_protocol: bool,
    client: Client,
    tunnel: Arc<Mutex<Option<Tunnel>>>,
    status: Arc<Mutex<TransportStatus>>,
    events: broadcast::Sender<TransportEvent>,
}

impl OpenTunnelTransport {
    pub fn new(
        profile: impl Into<String>,
        route: impl Into<String>,
        local_target: impl Into<String>,
        proxy_protocol: bool,
    ) -> Result<Self, TransportError> {
        let profile = profile.into();
        let route = route.into();
        let target = local_target.into();
        if profile.trim().is_empty() || route.trim().is_empty() {
            return Err(TransportError::InvalidTarget(
                "OpenTunnel profile and route must not be empty".to_string(),
            ));
        }
        let route_value = if proxy_protocol {
            Route::new(target.clone()).with_proxy_protocol(Some(ProxyProtocol::V2))
        } else {
            Route::new(target.clone())
        };
        route_value
            .validate(&route)
            .map_err(TransportError::InvalidTarget)?;
        let (events, _) = broadcast::channel(32);
        Ok(Self {
            profile,
            route,
            target,
            proxy_protocol,
            client: Client::default(),
            tunnel: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new(TransportStatus::stopped())),
            events,
        })
    }

    fn routes(&self) -> BTreeMap<String, Route> {
        let mut routes = BTreeMap::new();
        let route = if self.proxy_protocol {
            Route::new(self.target.clone()).with_proxy_protocol(Some(ProxyProtocol::V2))
        } else {
            Route::new(self.target.clone())
        };
        routes.insert(self.route.clone(), route);
        routes
    }

    fn endpoint_for(route: &str, hostname: &str) -> String {
        format!("https://{route}.{hostname}")
    }
}

impl TransportProvider for OpenTunnelTransport {
    fn name(&self) -> &'static str {
        "opentunnel"
    }

    fn start(&self) -> BoxFuture<Result<TransportStatus, TransportError>> {
        let profile = self.profile.clone();
        let route = self.route.clone();
        let client = self.client.clone();
        let status = Arc::clone(&self.status);
        let events = self.events.clone();
        let slot = Arc::clone(&self.tunnel);
        let routes = self.routes();
        Box::pin(async move {
            {
                let guard = status.lock().unwrap_or_else(|e| e.into_inner());
                if guard.state == TransportState::Ready && slot.lock().unwrap().is_some() {
                    return Ok(guard.clone());
                }
            }
            *status.lock().unwrap_or_else(|e| e.into_inner()) = TransportStatus {
                state: TransportState::Starting,
                endpoint: None,
                hostname: None,
                last_error: None,
            };
            let _ = events.send(TransportEvent::Connecting);
            let identity = client
                .ensure(&profile)
                .await
                .map_err(|error| TransportError::OpenTunnel(error.to_string()))?;
            let tunnel = client
                .connect(&profile, routes)
                .map_err(|error| TransportError::OpenTunnel(error.to_string()))?;
            let mut status_watch = tunnel.status_watch();
            let mut tunnel_events = tunnel.subscribe();
            let ready_route = route.clone();
            let ready_status = Arc::clone(&status);
            let ready_events = events.clone();
            let hostname = identity.hostname.clone();
            if hostname.is_empty() {
                let error = "OpenTunnel returned no hostname".to_string();
                *status.lock().unwrap_or_else(|e| e.into_inner()) = TransportStatus {
                    state: TransportState::Error,
                    endpoint: None,
                    hostname: None,
                    last_error: Some(error.clone()),
                };
                let _ = events.send(TransportEvent::Disconnected {
                    reason: error.clone(),
                });
                return Err(TransportError::OpenTunnel(error));
            }
            let attached = tokio::time::timeout(std::time::Duration::from_secs(30), async {
                loop {
                    {
                        let guard = status_watch.borrow();
                        if guard.state == TunnelState::Connected {
                            return Ok(());
                        }
                        if guard.state == TunnelState::Stopped {
                            return Err(guard
                                .last_error
                                .clone()
                                .unwrap_or_else(|| "OpenTunnel stopped before attaching".into()));
                        }
                    }
                    if status_watch.changed().await.is_err() {
                        return Err("OpenTunnel status channel closed".into());
                    }
                }
            })
            .await
            .unwrap_or_else(|_| Err("OpenTunnel attach timed out".to_string()));
            if let Err(message) = attached {
                *status.lock().unwrap_or_else(|e| e.into_inner()) = TransportStatus {
                    state: TransportState::Error,
                    endpoint: None,
                    hostname: None,
                    last_error: Some(message.clone()),
                };
                let _ = events.send(TransportEvent::Disconnected {
                    reason: message.clone(),
                });
                return Err(TransportError::OpenTunnel(message));
            }
            let endpoint = Self::endpoint_for(&ready_route, &hostname);
            let next = TransportStatus {
                state: TransportState::Ready,
                endpoint: Some(endpoint.clone()),
                hostname: Some(hostname.clone()),
                last_error: None,
            };
            *ready_status.lock().unwrap_or_else(|e| e.into_inner()) = next.clone();
            let _ = ready_events.send(TransportEvent::Ready {
                endpoint: endpoint.clone(),
            });
            {
                let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
                *guard = Some(tunnel);
            }
            let live_status = Arc::clone(&status);
            let live_events = events.clone();
            let live_route = route.clone();
            let live_hostname = hostname.clone();
            tokio::spawn(async move {
                loop {
                    match tunnel_events.recv().await {
                        Ok(Event::Reconnecting { attempt, .. }) => {
                            let mut lock = live_status.lock().unwrap_or_else(|e| e.into_inner());
                            lock.state = TransportState::Reconnecting;
                            lock.last_error = Some(format!("Reintento #{attempt}"));
                            drop(lock);
                            let _ = live_events.send(TransportEvent::Reconnecting { attempt });
                        }
                        Ok(Event::Connected { .. }) => {
                            let endpoint =
                                Self::endpoint_for(&live_route, &live_hostname);
                            let mut lock = live_status.lock().unwrap_or_else(|e| e.into_inner());
                            lock.state = TransportState::Ready;
                            lock.endpoint = Some(endpoint.clone());
                            lock.hostname = Some(live_hostname.clone());
                            lock.last_error = None;
                            drop(lock);
                            let _ = live_events.send(TransportEvent::Ready { endpoint });
                        }
                        Ok(Event::Disconnected { reason }) => {
                            let mut lock = live_status.lock().unwrap_or_else(|e| e.into_inner());
                            lock.state = TransportState::Reconnecting;
                            lock.last_error = Some(reason.clone());
                            drop(lock);
                            let _ = live_events.send(TransportEvent::Disconnected { reason });
                        }
                        Ok(Event::Stopped { error }) => {
                            let mut lock = live_status.lock().unwrap_or_else(|e| e.into_inner());
                            lock.state = if error.is_some() {
                                TransportState::Error
                            } else {
                                TransportState::Stopped
                            };
                            lock.last_error = error;
                            drop(lock);
                            let _ = live_events.send(TransportEvent::Stopped);
                            break;
                        }
                        Ok(_) => {}
                        Err(broadcast::error::RecvError::Lagged(_)) => {}
                        Err(broadcast::error::RecvError::Closed) => break,
                    }
                }
            });
            Ok(next)
        })
    }

    fn stop(&self) -> BoxFuture<Result<(), TransportError>> {
        let tunnel = self
            .tunnel
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let status = Arc::clone(&self.status);
        let events = self.events.clone();
        Box::pin(async move {
            if let Some(tunnel) = tunnel {
                let _ = tunnel.close().await;
            }
            *status.lock().unwrap_or_else(|e| e.into_inner()) = TransportStatus::stopped();
            let _ = events.send(TransportEvent::Stopped);
            Ok(())
        })
    }

    fn status(&self) -> TransportStatus {
        self.status
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn endpoint(&self) -> Option<String> {
        self.status().endpoint
    }

    fn rotate(&self) -> BoxFuture<Result<TransportStatus, TransportError>> {
        let stop = self.stop();
        let start = self.start();
        Box::pin(async move {
            stop.await?;
            start.await
        })
    }

    fn events(&self) -> broadcast::Receiver<TransportEvent> {
        self.events.subscribe()
    }
}

fn host_of(url: &str) -> String {
    url.split("://")
        .nth(1)
        .unwrap_or(url)
        .split('/')
        .next()
        .unwrap_or("")
        .split(':')
        .next()
        .unwrap_or("")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("runtime")
            .block_on(future)
    }

    #[test]
    fn direct_transport_reports_configured_endpoint_and_events() {
        let transport = DirectTransport::new(Some("https://fleet.example.com/".into()));
        let mut events = transport.events();
        let status = poll(transport.start()).expect("start");
        assert_eq!(status.state, TransportState::Ready);
        assert_eq!(status.endpoint.as_deref(), Some("https://fleet.example.com"));
        assert_eq!(status.hostname.as_deref(), Some("fleet.example.com"));
        assert!(matches!(
            events.try_recv().expect("event"),
            TransportEvent::Ready { endpoint } if endpoint == "https://fleet.example.com"
        ));
        assert_eq!(transport.endpoint().as_deref(), Some("https://fleet.example.com"));
        poll(transport.stop()).expect("stop");
        assert_eq!(transport.status().state, TransportState::Stopped);
    }

    #[test]
    fn opentunnel_validates_route_and_formats_endpoint() {
        assert!(OpenTunnelTransport::new("", "fleet", "127.0.0.1:8788", false).is_err());
        let transport =
            OpenTunnelTransport::new("default", "fleet", "127.0.0.1:8788", true).expect("valid");
        assert_eq!(transport.name(), "opentunnel");
        assert_eq!(
            OpenTunnelTransport::endpoint_for("fleet", "abc.opentunnel.xyz"),
            "https://fleet.abc.opentunnel.xyz"
        );
        assert_eq!(
            transport
                .routes()
                .get("fleet")
                .map(|route| route.target.as_str()),
            Some("127.0.0.1:8788")
        );
        assert_eq!(transport.status().state, TransportState::Stopped);
    }

    #[test]
    fn transport_status_labels_are_spanish() {
        assert_eq!(TransportState::Ready.label(), "Listo");
        assert_eq!(TransportState::Reconnecting.label(), "Reconectando");
        assert_eq!(TransportState::Error.label(), "Error");
    }
}
