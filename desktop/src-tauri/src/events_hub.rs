use crate::commands::{ChatStreamEvent, DualAiInfo};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tokio::sync::broadcast;

pub const EVENT_CHAT_STREAM: &str = "chat_stream_event";
pub const EVENT_STORIES_CHANGED: &str = "stories_changed";
pub const EVENT_LAN_STATE_CHANGED: &str = "lan_state_changed";
pub const EVENT_AI_STATUS_CHANGED: &str = "ai_status_changed";

#[derive(Debug, Clone, Serialize)]
pub struct StoriesChangedEvent {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub story_id: Option<String>,
    pub reason: String,
}

#[derive(Debug, Clone)]
pub enum HubEvent {
    ChatStream(ChatStreamEvent),
    StoryUpdated { story_id: String, reason: String },
    StoriesChanged { reason: String },
    AiStatus(DualAiInfo),
    SessionRevoked { device_id: Option<String>, reason: String },
    ServerPaused { reason: String },
}

/// Bus eventi condiviso in tempo reale tra finestra Desktop Tauri e stream SSE verso Android.
pub struct SharedEventHub {
    app_handle: Mutex<Option<AppHandle>>,
    tx: broadcast::Sender<HubEvent>,
}

impl SharedEventHub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(512);
        Self {
            app_handle: Mutex::new(None),
            tx,
        }
    }

    pub fn attach_app_handle(&self, handle: AppHandle) {
        if let Ok(mut g) = self.app_handle.lock() {
            *g = Some(handle);
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<HubEvent> {
        self.tx.subscribe()
    }

    pub fn emit_chat(&self, event: ChatStreamEvent) {
        if let Ok(g) = self.app_handle.lock() {
            if let Some(app) = g.as_ref() {
                let _ = app.emit(EVENT_CHAT_STREAM, &event);
            }
        }
        let _ = self.tx.send(HubEvent::ChatStream(event));
    }

    pub fn emit_story_updated(&self, story_id: &str, reason: &str) {
        if let Ok(g) = self.app_handle.lock() {
            if let Some(app) = g.as_ref() {
                let _ = app.emit(
                    EVENT_STORIES_CHANGED,
                    StoriesChangedEvent {
                        story_id: Some(story_id.to_string()),
                        reason: reason.to_string(),
                    },
                );
            }
        }
        let _ = self.tx.send(HubEvent::StoryUpdated {
            story_id: story_id.to_string(),
            reason: reason.to_string(),
        });
    }

    pub fn emit_stories_changed(&self, reason: &str) {
        if let Ok(g) = self.app_handle.lock() {
            if let Some(app) = g.as_ref() {
                let _ = app.emit(
                    EVENT_STORIES_CHANGED,
                    StoriesChangedEvent {
                        story_id: None,
                        reason: reason.to_string(),
                    },
                );
            }
        }
        let _ = self.tx.send(HubEvent::StoriesChanged {
            reason: reason.to_string(),
        });
    }

    pub fn emit_ai_status(&self, info: DualAiInfo) {
        if let Ok(g) = self.app_handle.lock() {
            if let Some(app) = g.as_ref() {
                let _ = app.emit(EVENT_AI_STATUS_CHANGED, &info);
            }
        }
        let _ = self.tx.send(HubEvent::AiStatus(info));
    }

    pub fn emit_session_revoked(&self, device_id: Option<String>, reason: &str) {
        let _ = self.tx.send(HubEvent::SessionRevoked {
            device_id,
            reason: reason.to_string(),
        });
    }

    pub fn emit_server_paused(&self, reason: &str) {
        let _ = self.tx.send(HubEvent::ServerPaused {
            reason: reason.to_string(),
        });
    }

    pub fn emit_lan_state_to_desktop<T: Serialize>(&self, status: &T) {
        if let Ok(g) = self.app_handle.lock() {
            if let Some(app) = g.as_ref() {
                let _ = app.emit(EVENT_LAN_STATE_CHANGED, status);
            }
        }
    }
}

impl Default for SharedEventHub {
    fn default() -> Self {
        Self::new()
    }
}
