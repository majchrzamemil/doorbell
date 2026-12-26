use axum::extract::ws::Message;
use axum::extract::State;
use axum::routing::get;
use axum::{extract::ConnectInfo, response::IntoResponse, routing::any, Json, Router};
use chrono::{DateTime, Utc};
use chrono_tz::{Europe::Warsaw, Tz};
use rppal::gpio::{Gpio, Level};
use serde_json::json;
use std::error::Error;
use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use tower_http::trace::{DefaultMakeSpan, TraceLayer};
// Gpio uses BCM pin numbering. BCM GPIO 23 is tied to physical pin 16.
const GPIO_SENSOR: u8 = 23;

//API definition
//[0] - doorbell
//[1] - error

#[derive(Clone)]
struct AppState {
    gpio_state: Arc<AtomicBool>,
    nr_of_clients: Arc<AtomicU8>,
    last_ring: Arc<Mutex<Option<DateTime<Tz>>>>,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                format!("{}=debug,tower_http=debug", env!("CARGO_CRATE_NAME")).into()
            }),
        )
        .with(
            tracing_subscriber::fmt::layer()
                .with_line_number(true)
                .with_file(true)
                .with_thread_names(true)
                .with_thread_ids(true),
        )
        .init();

    let state = AppState {
        gpio_state: Arc::new(AtomicBool::new(false)),
        nr_of_clients: Arc::new(AtomicU8::new(0)),
        last_ring: Arc::new(Mutex::new(None)),
    };
    let gpio_state = state.clone();

    let app = Router::new()
        .route("/doorbell", any(ws_handler))
        .route("/health", get(health))
        .with_state(state)
        .layer(TraceLayer::new_for_http().make_span_with(DefaultMakeSpan::default()));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await?;
    tracing::info!("listening on {}", listener.local_addr()?);

    tokio::select! {
        res = axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(async {
            let mut terminate = tokio::signal::unix::signal(
                tokio::signal::unix::SignalKind::terminate(),
            )
            .expect("failed to install SIGTERM handler");
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = terminate.recv() => {},
            }
        }) => res?,
        res = gpio_hander(gpio_state) => res?,
    }

    tracing::info!("Finished");
    Ok(())
}

async fn gpio_hander(state: AppState) -> Result<(), io::Error> {
    let gpio = Gpio::new().map_err(|e| {
        tracing::error!(error = %e, "Unable to init GPIO");
        io::Error::other("can't init GPIO")
    })?;
    let pin = gpio.get(GPIO_SENSOR).map_err(|e| {
        tracing::error!(error = %e, "Unable to get GPIO pin {GPIO_SENSOR}");
        io::Error::other("can't get GPIO pin")
    })?;
    let pin = pin.into_input_pullup();
    tracing::info!("Successfully initialized GPIO pin {GPIO_SENSOR}");

    loop {
        if pin.read() == Level::Low {
            if !state.gpio_state.load(Ordering::Acquire) {
                state.gpio_state.store(true, Ordering::Release);
                *state.last_ring.lock().unwrap() = Some(Utc::now().with_timezone(&Warsaw));
                tracing::info!("State updated to true");
            }
        } else if state.gpio_state.load(Ordering::Acquire) {
            state.gpio_state.store(false, Ordering::Release);
            tracing::info!("State updated to false");
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

async fn ws_handler(
    ws: axum::extract::WebSocketUpgrade,
    ConnectInfo(addr): ConnectInfo<SocketAddr>,
    State(state): State<AppState>,
) -> impl IntoResponse {
    tracing::info!("WS handler");
    let upgrade = ws.on_upgrade(move |socket| handle_socket(socket, addr, state));
    tracing::info!("upgrade finished");
    upgrade
}

async fn handle_socket(
    mut socket: axum::extract::ws::WebSocket,
    who: SocketAddr,
    state: AppState,
) {
    tracing::info!("Connected client: {who}");
    state.nr_of_clients.fetch_add(1, Ordering::AcqRel);

    loop {
        if state.gpio_state.load(Ordering::Acquire) {
            tracing::info!("doorbell");
            if send_message(&mut socket, Message::Binary(vec![0]))
                .await
                .is_none()
            {
                break;
            }
            tracing::info!("Message successfuly sent");
            tokio::time::sleep(Duration::from_millis(2500)).await;
        } else {
            if send_message(&mut socket, Message::Ping(vec![]))
                .await
                .is_none()
            {
                tracing::warn!("Client disconnected");
                break;
            }
            tokio::time::sleep(Duration::from_millis(1000)).await;
        }
    }
    state.nr_of_clients.fetch_sub(1, Ordering::AcqRel);
    tracing::info!("Closing connection with: {who}");
}

async fn send_message(socket: &mut axum::extract::ws::WebSocket, msg: Message) -> Option<()> {
    if let Err(e) = socket.send(msg).await {
        tracing::error!(err = ?e, "Encountered error while sending to socket");
        return None;
    }
    Some(())
}

async fn health(State(state): State<AppState>) -> Json<serde_json::Value> {
    let last_ring = state.last_ring.lock().unwrap().clone();
    Json(json!({
        "ws_clients": state.nr_of_clients.load(Ordering::Acquire),
        "last_ring": last_ring.map(|dt| dt.to_rfc3339()),
    }))
}
