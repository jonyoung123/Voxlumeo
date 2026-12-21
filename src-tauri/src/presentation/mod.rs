//! Authoritative program state shared by every output (AGENTS.md §10).
//!
//! `PresentationState` owns one `ProgramState` behind a mutex. Each change
//! is published three ways from the same state:
//! - the operator window gets the full `ProgramSnapshot` (`presentation:program-updated`);
//! - the projector window gets only its `RenderPayload` (`audience:render`);
//! - the overlay server reads a `watch` channel holding the overlay `RenderPayload`.

pub mod audience;
pub mod content;
pub mod follow;
pub mod frame;
pub mod program;

use std::sync::{Arc, Mutex};

use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::watch;

use crate::errors::{AppError, AppResult};
use program::{OutputTarget, ProgramSnapshot, ProgramState, RenderPayload};

pub const EVENT_PROGRAM_UPDATED: &str = "presentation:program-updated";
pub const EVENT_AUDIENCE_RENDER: &str = "audience:render";
pub const EVENT_DISPLAY_STATUS: &str = "presentation:display-status";
pub const MAIN_LABEL: &str = "main";

pub struct PresentationState {
    program: Mutex<ProgramState>,
    overlay: watch::Sender<Arc<RenderPayload>>,
}

/// The result of a change, ready to publish.
pub struct ProgramUpdate {
    pub snapshot: ProgramSnapshot,
    pub projector: RenderPayload,
}

pub fn random_hex(bytes: usize) -> AppResult<String> {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).map_err(|e| AppError::Internal(e.to_string()))?;
    Ok(buf.iter().map(|b| format!("{b:02x}")).collect())
}

impl PresentationState {
    pub fn new() -> AppResult<Self> {
        let program = ProgramState::new(random_hex(8)?);
        let (overlay, _) = watch::channel(Arc::new(program.render(OutputTarget::Overlay)));
        Ok(Self {
            program: Mutex::new(program),
            overlay,
        })
    }

    pub fn subscribe_overlay(&self) -> watch::Receiver<Arc<RenderPayload>> {
        self.overlay.subscribe()
    }

    fn lock(&self) -> AppResult<std::sync::MutexGuard<'_, ProgramState>> {
        self.program
            .lock()
            .map_err(|_| AppError::Internal("program lock poisoned".into()))
    }

    pub fn snapshot(&self) -> AppResult<ProgramSnapshot> {
        Ok(self.lock()?.snapshot())
    }

    /// Read the program without changing it.
    pub fn read<T>(&self, look: impl FnOnce(&ProgramState) -> T) -> AppResult<T> {
        let program = self.lock()?;
        Ok(look(&program))
    }

    pub fn render(&self, target: OutputTarget) -> AppResult<RenderPayload> {
        Ok(self.lock()?.render(target))
    }

    /// Apply a change; outputs are only notified when the revision moved.
    pub fn apply<T>(
        &self,
        change: impl FnOnce(&mut ProgramState) -> AppResult<T>,
    ) -> AppResult<(T, Option<ProgramUpdate>)> {
        let mut program = self.lock()?;
        let before = program.revision();
        let value = change(&mut program)?;
        if program.revision() == before {
            return Ok((value, None));
        }
        let update = ProgramUpdate {
            snapshot: program.snapshot(),
            projector: program.render(OutputTarget::Projector),
        };
        self.overlay
            .send_replace(Arc::new(program.render(OutputTarget::Overlay)));
        Ok((value, Some(update)))
    }
}

/// Deliver an update to the operator and projector windows. Emitting to a
/// window that is not open is a no-op.
pub fn publish<R: Runtime>(app: &AppHandle<R>, update: Option<ProgramUpdate>) {
    if let Some(update) = update {
        if let Err(err) = app.emit_to(MAIN_LABEL, EVENT_PROGRAM_UPDATED, &update.snapshot) {
            log::warn!("program update not delivered to operator: {err}");
        }
        let _ = app.emit_to(
            audience::AUDIENCE_LABEL,
            EVENT_AUDIENCE_RENDER,
            &update.projector,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::content::{ContentBlock, ContentKind, ContentRef, PresentableContent};

    #[test]
    fn overlay_channel_follows_program_changes_only() {
        let state = PresentationState::new().unwrap();
        let mut rx = state.subscribe_overlay();
        assert!(!rx.borrow_and_update().visible);
        let (_, update) = state
            .apply(|p| {
                let _: () = p.set_locked(false);
                Ok(())
            })
            .unwrap();
        assert!(update.is_none(), "no-op must not notify outputs");
        assert!(!rx.has_changed().unwrap());
        let content = PresentableContent {
            content_ref: ContentRef::Song {
                song_id: "x".into(),
                lines_per_block: None,
            },
            kind: ContentKind::Song,
            title: "T".into(),
            subtitle: String::new(),
            blocks: vec![ContentBlock {
                label: "1".into(),
                lines: vec!["hello".into()],
                meta: "T".into(),
                start_ms: None,
            }],
            notice: None,
        };
        let (_, update) = state.apply(|p| p.take(content, 0, 0)).unwrap();
        assert!(update.unwrap().projector.visible);
        assert!(rx.has_changed().unwrap());
        assert_eq!(rx.borrow_and_update().lines, vec!["hello"]);
    }
}
