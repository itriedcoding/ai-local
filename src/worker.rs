//! Background networking.
//!
//! One dedicated thread owns a small tokio runtime; the UI thread never blocks.
//! Requests are cancellable and all progress arrives as messages polled once
//! per frame.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::api::{ApiError, ChatRequest, StreamEvent, Usage, VlyClient};
use crate::model::ModelInfo;

pub enum Command {
    /// Fetch the model list with the given key.
    ListModels { key: String },
    /// Start a chat completion.
    Chat {
        chat_id: String,
        key: String,
        request: ChatRequest,
    },
}

pub enum Event {
    Models {
        result: Result<Vec<ModelInfo>, ApiError>,
    },
    ChatDelta {
        chat_id: String,
        text: String,
    },
    ChatDone {
        chat_id: String,
        usage: Usage,
        elapsed_ms: u64,
    },
    ChatFailed {
        chat_id: String,
        error: ApiError,
    },
}

pub struct Worker {
    tx: UnboundedSender<Command>,
    rx: std::sync::mpsc::Receiver<Event>,
    cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
}

impl Worker {
    /// Start the networking thread. `notify` is called after every event so the
    /// UI can repaint without polling at full frame rate.
    pub fn spawn(notify: impl Fn() + Send + Sync + 'static) -> Self {
        let (cmd_tx, mut cmd_rx) = unbounded_channel::<Command>();
        let (event_tx, event_rx) = std::sync::mpsc::channel::<Event>();
        let cancels = Arc::new(Mutex::new(HashMap::<String, Arc<AtomicBool>>::new()));
        let cancels_thread = cancels.clone();
        let notify = Arc::new(notify);

        std::thread::Builder::new()
            .name("vly-net".into())
            .stack_size(1024 * 1024)
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(err) => {
                        let _ = event_tx.send(Event::Models {
                            result: Err(ApiError::Network(format!(
                                "Could not start the network runtime: {err}"
                            ))),
                        });
                        let _ = notify();
                        return;
                    }
                };

                runtime.block_on(async move {
                    while let Some(command) = cmd_rx.recv().await {
                        match command {
                            Command::ListModels { key } => {
                                let tx = event_tx.clone();
                                let notify = notify.clone();
                                tokio::spawn(async move {
                                    let result = match VlyClient::new(key) {
                                        Ok(client) => client.list_models().await,
                                        Err(err) => Err(err),
                                    };
                                    let _ = tx.send(Event::Models { result });
                                    let _ = notify();
                                });
                            }
                            Command::Chat {
                                chat_id,
                                key,
                                request,
                            } => {
                                let tx = event_tx.clone();
                                let notify = notify.clone();
                                let cancels = cancels_thread.clone();
                                tokio::spawn(async move {
                                    run_chat(chat_id, key, request, tx, notify, cancels).await;
                                });
                            }
                        }
                    }
                });
            })
            .expect("failed to start the networking thread");

        Self {
            tx: cmd_tx,
            rx: event_rx,
            cancels,
        }
    }

    pub fn send(&self, command: Command) {
        let _ = self.tx.send(command);
    }

    /// Stop a running completion; safe to call for unknown ids.
    pub fn cancel(&self, chat_id: &str) {
        if let Some(flag) = self
            .cancels
            .lock()
            .ok()
            .and_then(|map| map.get(chat_id).cloned())
        {
            flag.store(true, Ordering::SeqCst);
        }
    }

    /// Drain everything that happened since the last frame.
    pub fn poll(&self) -> Vec<Event> {
        let mut events = Vec::new();
        while let Ok(event) = self.rx.try_recv() {
            events.push(event);
        }
        events
    }
}

async fn run_chat(
    chat_id: String,
    key: String,
    request: ChatRequest,
    tx: std::sync::mpsc::Sender<Event>,
    notify: Arc<dyn Fn() + Send + Sync>,
    cancels: Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>,
) {
    let flag = Arc::new(AtomicBool::new(false));
    if let Ok(mut map) = cancels.lock() {
        map.insert(chat_id.clone(), flag.clone());
    }
    let started = Instant::now();

    let client = match VlyClient::new(key) {
        Ok(client) => client,
        Err(error) => {
            let _ = tx.send(Event::ChatFailed {
                chat_id: chat_id.clone(),
                error,
            });
            let _ = notify();
            finish(&cancels, &chat_id);
            return;
        }
    };

    let mut usage = Usage::default();
    let result = client
        .chat(&request, &flag, |event| match event {
            StreamEvent::Delta(text) => {
                let _ = tx.send(Event::ChatDelta {
                    chat_id: chat_id.clone(),
                    text,
                });
                let _ = notify();
            }
            StreamEvent::Usage(u) => usage = u,
        })
        .await;

    match result {
        Ok(final_usage) => {
            let usage = if final_usage != Usage::default() {
                final_usage
            } else {
                usage
            };
            let _ = tx.send(Event::ChatDone {
                chat_id: chat_id.clone(),
                usage,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
        Err(ApiError::Cancelled) => {
            let _ = tx.send(Event::ChatDone {
                chat_id: chat_id.clone(),
                usage,
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
        Err(error) => {
            let _ = tx.send(Event::ChatFailed {
                chat_id: chat_id.clone(),
                error,
            });
        }
    }
    let _ = notify();
    finish(&cancels, &chat_id);
}

fn finish(cancels: &Arc<Mutex<HashMap<String, Arc<AtomicBool>>>>, chat_id: &str) {
    if let Ok(mut map) = cancels.lock() {
        map.remove(chat_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ChatTurn;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    /// Local SSE server: proves the worker -> client -> UI event path works.
    fn serve_once(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            if let Ok((mut socket, _)) = listener.accept() {
                let mut buf = [0u8; 4096];
                let _ = socket.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n{body}"
                );
                let _ = socket.write_all(response.as_bytes());
                let _ = socket.flush();
            }
        });
        format!("http://{addr}")
    }

    fn wait_for<F>(worker: &Worker, mut done: F) -> Vec<Event>
    where
        F: FnMut(&[Event]) -> bool,
    {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut events = Vec::new();
        while Instant::now() < deadline {
            events.extend(worker.poll());
            if done(&events) {
                return events;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("timed out waiting for events; got {} so far", events.len());
    }

    #[test]
    fn chat_events_flow_from_the_worker_to_the_ui_thread() {
        let base = serve_once(concat!(
            "data: {\"choices\":[{\"delta\":{\"content\":\"a\"}}]}\n\n",
            "data: {\"choices\":[{\"delta\":{\"content\":\"b\"}}],\"usage\":{\"prompt_tokens\":1,\"completion_tokens\":2}}\n\n",
            "data: [DONE]\n\n"
        ));
        std::env::set_var("VLY_GATEWAY_URL", &base);
        let worker = Worker::spawn(|| {});
        worker.send(Command::Chat {
            chat_id: "c1".into(),
            key: "test".into(),
            request: ChatRequest {
                model: "m".into(),
                messages: vec![ChatTurn {
                    role: "user",
                    content: "hi".into(),
                }],
                temperature: None,
                max_tokens: None,
                stream: true,
            },
        });

        let events = wait_for(&worker, |events| {
            events
                .iter()
                .any(|e| matches!(e, Event::ChatDone { .. } | Event::ChatFailed { .. }))
        });

        let mut text = String::new();
        let mut done = false;
        for event in &events {
            match event {
                Event::ChatDelta { text: t, .. } => text.push_str(t),
                Event::ChatDone { usage, .. } => {
                    assert_eq!(usage.completion_tokens, 2);
                    done = true;
                }
                Event::ChatFailed { error, .. } => panic!("chat failed: {error}"),
                Event::Models { .. } => {}
            }
        }
        assert!(done);
        assert_eq!(text, "ab");
        std::env::remove_var("VLY_GATEWAY_URL");
    }

    #[test]
    fn missing_key_fails_without_touching_the_network() {
        let worker = Worker::spawn(|| {});
        worker.send(Command::ListModels { key: String::new() });
        let events = wait_for(&worker, |events| !events.is_empty());
        match &events[0] {
            Event::Models { result: Err(ApiError::MissingKey) } => {}
            _ => panic!("expected MissingKey, got something else"),
        }
    }
}
