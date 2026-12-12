//! Unattended scheduled-task runner.
//!
//! `scheduled.run` has always created the session and the run row, but nothing
//! ever called it on a timer, so no task has ever run by itself. This loop is
//! that caller: it asks host-core which tasks are due, starts one turn per
//! task, and settles the run either immediately (start failed) or at turn end
//! through `events::handle_agent_event`.
//!
//! Only tasks whose `config_json.permissionMode` is `auto` are started: an
//! unattended `ask` run would block on an approval nobody is there to give.

use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::router;
use crate::state::AppState;

/// The cadence grid is hours at its finest, so a minute is precise enough
/// while keeping the poll free.
const TICK: Duration = Duration::from_secs(60);
/// Let the host handshake and sidecar configure settle before the first poll.
const FIRST_TICK_DELAY: Duration = Duration::from_secs(15);

pub fn start(app: tauri::AppHandle, state: Arc<AppState>) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_TICK_DELAY).await;
        loop {
            tick(&app, &state).await;
            tokio::time::sleep(TICK).await;
        }
    });
}

async fn tick(app: &tauri::AppHandle, state: &Arc<AppState>) {
    // The host answers `scheduled.due`; the sidecar owns the turn. Without both
    // there is nothing to start, and retrying next tick is the correct answer.
    if !state.host.is_available() || !state.sidecar.is_available() {
        return;
    }
    let due = match state.host.call("scheduled.due", json!({})).await {
        Ok(reply) => reply,
        Err(error) => {
            log::warn!("scheduled.due failed: {error}");
            return;
        }
    };
    for task in due
        .get("tasks")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
    {
        let Some(task_id) = task.get("id").and_then(Value::as_str) else {
            continue;
        };
        let permission_mode = task
            .get("permissionMode")
            .and_then(Value::as_str)
            .unwrap_or("ask");
        if permission_mode != "auto" {
            log::debug!(
                "scheduled task {task_id} is due but permissionMode is {permission_mode}, not auto"
            );
            continue;
        }
        run_task(app, state, task_id).await;
    }
}

/// Start one unattended turn. A failed start settles the run here so the next
/// interval can retry instead of leaving a `running` row that blocks the task.
async fn run_task(app: &tauri::AppHandle, state: &Arc<AppState>, task_id: &str) {
    let start = match state
        .host
        .call(
            "scheduled.run",
            json!({ "id": task_id, "permissionMode": "auto" }),
        )
        .await
    {
        Ok(reply) => reply,
        Err(error) => {
            log::warn!("scheduled.run({task_id}) failed: {error}");
            return;
        }
    };
    let Some(session_id) = start.get("sessionId").and_then(Value::as_str) else {
        log::warn!("scheduled.run({task_id}) returned no session");
        return;
    };
    let prompt = start.get("prompt").and_then(Value::as_str).unwrap_or("");
    // Reuse the renderer's turn flow: the same launch resolution, durable user
    // row and sidecar handoff a typed prompt gets.
    let envelope = router::route(
        app.clone(),
        state,
        "pi-desktop/agent/prompt",
        &[json!({ "sessionId": session_id, "content": prompt })],
    )
    .await;
    if envelope.get("ok").and_then(Value::as_bool) == Some(true) {
        // The run is settled when this turn ends (agent_end / error).
        return;
    }
    let code = envelope
        .get("error")
        .and_then(|error| error.get("code"))
        .and_then(Value::as_str)
        .unwrap_or("AGENT_ERROR");
    log::warn!("scheduled turn for {task_id} did not start: {envelope}");
    if let Some(run_id) = start.get("runId").and_then(Value::as_str) {
        if let Err(error) = state
            .host
            .call(
                "scheduled.finishRun",
                json!({ "runId": run_id, "status": "error", "errorCode": code }),
            )
            .await
        {
            log::warn!("scheduled.finishRun failed: {error}");
        }
    }
}