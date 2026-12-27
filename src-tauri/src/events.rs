//! The event sink of the app: it emits core events to the webview.
use icm_core::{AppEvent, EventSink};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Runtime};

/// A sink that emits each event with its name and JSON payload.
pub fn tauri_sink<R: Runtime>(app: AppHandle<R>) -> EventSink {
    Arc::new(move |ev: AppEvent| {
        if let Err(e) = app.emit(ev.name(), ev.payload()) {
            eprintln!("icm-epic: emit {} failed: {e}", ev.name());
        }
    })
}
