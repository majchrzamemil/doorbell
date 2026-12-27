use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rusty_audio::Audio;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message;

const DEFAULT_SERVER: &str = "ws://doorbell.local:3000/doorbell";
const DEFAULT_SOUND: &str = "./client/doorbell-223669.mp3";

#[tokio::main]
async fn main() {
    let server = std::env::var("DOORBELL_URL").unwrap_or_else(|_| DEFAULT_SERVER.to_string());
    let sound_path = std::env::var("DOORBELL_SOUND").unwrap_or_else(|_| DEFAULT_SOUND.to_string());
    spawn_client(server, sound_path).await
}

async fn spawn_client(server: String, sound_path: String) {
    let mut reconnect_delay = Duration::from_secs(1);
    let max_reconnect_delay = Duration::from_secs(30);

    loop {
        println!("Connecting to {server}");
        let mut ws_stream = match connect_async(server.as_str()).await {
            Ok((stream, response)) => {
                println!("Handshake for client has been completed");
                println!("Server response was {response:?}");
                reconnect_delay = Duration::from_secs(1);
                stream
            }
            Err(e) => {
                println!("WebSocket handshake failed with {e}");
                tokio::time::sleep(reconnect_delay).await;
                reconnect_delay = (reconnect_delay * 2).min(max_reconnect_delay);
                continue;
            }
        };

        let resp = ws_stream.send(Message::Ping(vec![])).await;
        println!("Resp for ping: {resp:?}");

        let mut audio = Audio::new();
        audio.add("startup", sound_path.as_str());

        loop {
            let msg = match tokio::time::timeout(Duration::from_secs(5), ws_stream.next()).await {
                Ok(Some(msg)) => msg,
                Ok(None) => {
                    println!("connection closed");
                    break;
                }
                Err(_) => {
                    println!("connection timed out");
                    break;
                }
            };
            match msg {
                Ok(Message::Binary(vec)) => match &vec[..] {
                    [0] => {
                        println!("Tosia!!!!");
                        audio.play("startup");
                        audio.wait();
                    }
                    _ => println!("unexpected binary message: {vec:?}"),
                },
                Ok(Message::Close(_)) => {
                    println!("closed connection");
                    break;
                }
                Ok(Message::Ping(_)) | Ok(Message::Pong(_)) => {}
                Ok(other) => println!("ignoring message: {other:?}"),
                Err(e) => {
                    println!("WebSocket error: {e}");
                    break;
                }
            }
        }

        println!("Disconnected, reconnecting in {reconnect_delay:?}");
        tokio::time::sleep(reconnect_delay).await;
        reconnect_delay = (reconnect_delay * 2).min(max_reconnect_delay);
    }
}
