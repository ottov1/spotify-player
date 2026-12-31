//! WebSocket session with Soloist: one writer task, one reader task.
//!
//!   Engine ──mpsc<Command>──► writer ──text frame──► Soloist
//!   broadcast<EngineEvent> ◄── map ◄── reader ◄──── Soloist
//!
//! The socket closing means Soloist stopped: reported as `EngineEvent::Exited`.

use std::path::PathBuf;

use futures_util::{SinkExt, StreamExt};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::{connect_async, tungstenite::Message};

use crate::{
    EngineError,
    event::{self, EngineEvent},
    process,
    protocol::{Command, Event},
    volume,
};

/// Unrequested `queue_changed` broadcasts carry at most this many entries.
const QUEUE_BROADCAST_CAP: usize = 10;

/// `get_queue` limit meaning "all entries".
const QUEUE_ALL: u32 = 0;

/// Connects and starts both tasks. They end when the socket closes.
/// `data_dir` is Soloist's: volume is saved there, its log read on close.
pub(crate) async fn connect(
    port: u16,
    events: broadcast::Sender<EngineEvent>,
    data_dir: PathBuf,
) -> Result<mpsc::UnboundedSender<Command>, EngineError> {
    let url = format!("ws://127.0.0.1:{port}");
    let (socket, _) = connect_async(url.as_str()).await?;
    let (mut sink, mut stream) = socket.split();

    let (commands, mut rx) = mpsc::unbounded_channel::<Command>();
    let snapshot_requests = commands.clone();

    tokio::spawn(async move {
        while let Some(command) = rx.recv().await {
            if let Err(e) = sink.send(Message::text(command.to_json())).await {
                log::warn!("soloist socket write failed: {e}");
                break;
            }
        }
    });

    tokio::spawn(async move {
        // Set while a full `get_queue` is in flight, so its reply doesn't trigger another.
        let mut awaiting_full_queue = false;

        while let Some(frame) = stream.next().await {
            let text = match frame {
                Ok(Message::Text(text)) => text,
                Ok(Message::Close(_)) | Err(_) => break,
                Ok(_) => continue,
            };

            let event: Event = match serde_json::from_str(&text) {
                Ok(e) => e,
                Err(e) => {
                    log::warn!("unparsed soloist event ({e}): {text}");
                    continue;
                }
            };

            // Logged in (now, or after pairing): fetch a full snapshot. Asking earlier is an error.
            if let Event::AuthState {
                logged_in: true, ..
            } = event
            {
                let _ = snapshot_requests.send(Command::GetState);
                let _ = snapshot_requests.send(Command::GetQueue { limit: QUEUE_ALL });
                awaiting_full_queue = true;
            }

            // A capped broadcast may hide entries (autoplay comes last): fetch them all.
            if let Event::QueueChanged { upcoming } = &event {
                let full_reply = std::mem::take(&mut awaiting_full_queue);
                if !full_reply && upcoming.len() >= QUEUE_BROADCAST_CAP {
                    let _ = snapshot_requests.send(Command::GetQueue { limit: QUEUE_ALL });
                    awaiting_full_queue = true;
                }
            }

            // Err only means no subscribers yet: fine to drop.
            for mapped in event::map(event) {
                if let EngineEvent::Volume { percent } = mapped {
                    volume::save(&data_dir, percent);
                }
                let _ = events.send(mapped);
            }
        }

        let reason = format!("Soloist stopped ({})", process::last_log_line(&data_dir));
        log::warn!("{reason}");
        let _ = events.send(EngineEvent::Exited { reason });
    });

    Ok(commands)
}
