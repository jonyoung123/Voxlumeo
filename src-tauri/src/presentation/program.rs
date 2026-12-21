//! The authoritative program (what the audience sees) as a pure state
//! machine, so every rule is unit-tested without windows or sockets.
//!
//! Rules (AGENTS.md §5, §10):
//! - Only an explicit operator action changes program content.
//! - Every change bumps a monotonic `revision`; content-changing actions
//!   must name the revision they were based on (`StaleRevision` otherwise).
//! - Lock blocks replacing or clearing content. Blank/restore and line
//!   navigation of the approved item stay available.
//! - Blank hides output without forgetting what was live.
//! - A fresh launch starts blank with a new `epoch`; nothing is restored
//!   from disk.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::content::{ContentKind, ContentRef, PresentableContent};
use crate::errors::{AppError, AppResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StageLayout {
    LowerThird,
    Center,
    Fullscreen,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Plate {
    None,
    Translucent,
    Solid,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutputStyle {
    pub layout: StageLayout,
    pub align: TextAlign,
    /// Multiplier on the base text size (0.5–2.5).
    pub font_scale: f32,
    pub plate: Plate,
    /// Show the reference / title / author line.
    pub show_meta: bool,
    /// Safe margin as a percentage of the frame (0–20).
    pub margin: u8,
}

impl OutputStyle {
    /// Broadcast default: lower third over the camera, no plate (the camera
    /// stays visible), text shadow for contrast.
    pub const OVERLAY_DEFAULT: Self = Self {
        layout: StageLayout::LowerThird,
        align: TextAlign::Center,
        font_scale: 1.0,
        plate: Plate::None,
        show_meta: true,
        margin: 6,
    };

    /// Projector default: full screen, centred, opaque stage background.
    pub const PROJECTOR_DEFAULT: Self = Self {
        layout: StageLayout::Fullscreen,
        align: TextAlign::Center,
        font_scale: 1.0,
        plate: Plate::None,
        show_meta: true,
        margin: 6,
    };

    pub fn validate(&self) -> AppResult<()> {
        if !self.font_scale.is_finite() || !(0.5..=2.5).contains(&self.font_scale) {
            return Err(AppError::InvalidInput(
                "text size must be between 50% and 250%",
            ));
        }
        if self.margin > 20 {
            return Err(AppError::InvalidInput("margin must be at most 20%"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OutputTarget {
    Overlay,
    Projector,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "direction", rename_all = "camelCase")]
pub enum Navigation {
    Next,
    Previous,
    To { index: usize },
}

/// Operator view of the program (main window only).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramSnapshot {
    pub epoch: String,
    pub revision: u64,
    pub visible: bool,
    pub locked: bool,
    pub content: Option<PresentableContent>,
    pub block_index: usize,
    pub overlay_style: OutputStyle,
    pub projector_style: OutputStyle,
}

/// Public render contract shared by the OBS overlay and the projector:
/// approved text of the current block only. No candidates, transcripts,
/// errors or operator state.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderPayload {
    pub epoch: String,
    pub revision: u64,
    pub visible: bool,
    pub kind: Option<ContentKind>,
    pub lines: Vec<String>,
    pub meta: Option<String>,
    pub style: OutputStyle,
}

/// Read-only view of the live item for follow mode.
#[derive(Debug, Clone)]
pub struct LiveView {
    pub revision: u64,
    pub visible: bool,
    pub locked: bool,
    pub content: Option<Arc<PresentableContent>>,
    pub block: usize,
}

#[derive(Debug, Clone)]
pub struct ProgramState {
    epoch: String,
    revision: u64,
    visible: bool,
    locked: bool,
    content: Option<Arc<PresentableContent>>,
    block: usize,
    overlay_style: OutputStyle,
    projector_style: OutputStyle,
}

impl ProgramState {
    pub fn new(epoch: String) -> Self {
        Self {
            epoch,
            revision: 0,
            visible: false,
            locked: false,
            content: None,
            block: 0,
            overlay_style: OutputStyle::OVERLAY_DEFAULT,
            projector_style: OutputStyle::PROJECTOR_DEFAULT,
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// What follow mode needs, without cloning the live item.
    pub fn live(&self) -> LiveView {
        LiveView {
            revision: self.revision,
            visible: self.visible,
            locked: self.locked,
            content: self.content.clone(),
            block: self.block,
        }
    }

    fn check(&self, expected: u64) -> AppResult<()> {
        if expected == self.revision {
            Ok(())
        } else {
            Err(AppError::StaleRevision)
        }
    }

    fn bump(&mut self) {
        self.revision += 1;
    }

    pub fn take(
        &mut self,
        content: PresentableContent,
        block: usize,
        expected: u64,
    ) -> AppResult<()> {
        self.check(expected)?;
        if self.locked {
            return Err(AppError::ProgramLocked);
        }
        if content.blocks.is_empty() {
            return Err(AppError::InvalidInput("nothing to show"));
        }
        self.block = block.min(content.blocks.len() - 1);
        self.content = Some(Arc::new(content));
        self.visible = true;
        self.bump();
        Ok(())
    }

    /// Move within the approved item. Returns false at either end (no change).
    pub fn navigate(&mut self, nav: Navigation, expected: u64) -> AppResult<bool> {
        self.check(expected)?;
        let len = self
            .content
            .as_ref()
            .map(|c| c.blocks.len())
            .ok_or(AppError::InvalidInput("nothing is live"))?;
        let target = match nav {
            Navigation::Next => (self.block + 1 < len).then_some(self.block + 1),
            Navigation::Previous => self.block.checked_sub(1),
            Navigation::To { index } if index < len => Some(index),
            Navigation::To { .. } => return Err(AppError::InvalidInput("no such line")),
        };
        match target {
            Some(index) if index != self.block => {
                self.block = index;
                self.bump();
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// When Next/Previous runs past the live Scripture passage: the
    /// neighbouring verse of the same chapter to continue to, with the
    /// reference that is live now. `None` inside the passage, for songs and
    /// books, and before verse 1. (The end of a chapter is found when the
    /// next verse does not resolve.)
    pub fn continuation(&self, nav: Navigation) -> Option<(ContentRef, ContentRef)> {
        let content = self.content.as_ref()?;
        let at_edge = match nav {
            Navigation::Next => self.block + 1 >= content.blocks.len(),
            Navigation::Previous => self.block == 0,
            Navigation::To { .. } => false,
        };
        if !at_edge {
            return None;
        }
        let ContentRef::Scripture {
            edition,
            book,
            chapter,
            verse_start,
            verse_end,
        } = content.content_ref.base()
        else {
            return None;
        };
        let verse = match nav {
            Navigation::Next => verse_end.checked_add(1)?,
            _ => verse_start.checked_sub(1).filter(|v| *v >= 1)?,
        };
        Some((
            content.content_ref.clone(),
            ContentRef::Scripture {
                edition: edition.clone(),
                book: book.clone(),
                chapter: *chapter,
                verse_start: verse,
                verse_end: verse,
            },
        ))
    }

    /// Continue the live passage to its neighbouring verse (the operator
    /// pressed Next or Previous at its end). Allowed while locked: it stays
    /// in the chapter the operator approved, as Next always could. Rejected
    /// if the live item changed since `continuation` was read.
    pub fn continue_to(
        &mut self,
        content: PresentableContent,
        from: &ContentRef,
        backwards: bool,
        expected: u64,
    ) -> AppResult<()> {
        self.check(expected)?;
        if self.content.as_ref().map(|c| &c.content_ref) != Some(from) {
            return Err(AppError::StaleRevision);
        }
        if content.blocks.is_empty() {
            return Err(AppError::InvalidInput("nothing to show"));
        }
        self.block = if backwards {
            content.blocks.len() - 1
        } else {
            0
        };
        self.content = Some(Arc::new(content));
        self.bump();
        Ok(())
    }

    pub fn set_locked(&mut self, locked: bool) {
        if self.locked != locked {
            self.locked = locked;
            self.bump();
        }
    }

    /// Always allowed, even when locked.
    pub fn blank(&mut self) {
        if self.visible {
            self.visible = false;
            self.bump();
        }
    }

    pub fn restore(&mut self) -> AppResult<()> {
        if self.content.is_none() {
            return Err(AppError::InvalidInput("there is nothing to restore"));
        }
        if !self.visible {
            self.visible = true;
            self.bump();
        }
        Ok(())
    }

    pub fn clear(&mut self, expected: u64) -> AppResult<()> {
        self.check(expected)?;
        if self.locked {
            return Err(AppError::ProgramLocked);
        }
        self.content = None;
        self.visible = false;
        self.block = 0;
        self.bump();
        Ok(())
    }

    pub fn set_style(
        &mut self,
        target: OutputTarget,
        style: OutputStyle,
        expected: u64,
    ) -> AppResult<()> {
        self.check(expected)?;
        style.validate()?;
        match target {
            OutputTarget::Overlay => self.overlay_style = style,
            OutputTarget::Projector => self.projector_style = style,
        }
        self.bump();
        Ok(())
    }

    pub fn snapshot(&self) -> ProgramSnapshot {
        ProgramSnapshot {
            epoch: self.epoch.clone(),
            revision: self.revision,
            visible: self.visible,
            locked: self.locked,
            content: self.content.as_deref().cloned(),
            block_index: self.block,
            overlay_style: self.overlay_style,
            projector_style: self.projector_style,
        }
    }

    pub fn render(&self, target: OutputTarget) -> RenderPayload {
        let style = match target {
            OutputTarget::Overlay => self.overlay_style,
            OutputTarget::Projector => self.projector_style,
        };
        let block = self
            .content
            .as_ref()
            .filter(|_| self.visible)
            .and_then(|c| c.blocks.get(self.block).map(|b| (c.kind, b)));
        RenderPayload {
            epoch: self.epoch.clone(),
            revision: self.revision,
            visible: block.is_some(),
            kind: block.map(|(kind, _)| kind),
            lines: block.map(|(_, b)| b.lines.clone()).unwrap_or_default(),
            meta: block
                .filter(|_| style.show_meta)
                .map(|(_, b)| b.meta.clone()),
            style,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::presentation::content::{ContentBlock, ContentRef};

    fn item(blocks: usize) -> PresentableContent {
        PresentableContent {
            content_ref: ContentRef::Song {
                song_id: "x".into(),
                lines_per_block: None,
            },
            kind: ContentKind::Song,
            title: "Test".into(),
            subtitle: String::new(),
            blocks: (0..blocks)
                .map(|i| ContentBlock {
                    label: format!("B{i}"),
                    lines: vec![format!("line {i}")],
                    meta: "Test".into(),
                    start_ms: None,
                })
                .collect(),
            notice: None,
        }
    }

    #[test]
    fn starts_blank_and_take_shows_content() {
        let mut p = ProgramState::new("e1".into());
        assert!(!p.render(OutputTarget::Overlay).visible);
        p.take(item(3), 1, 0).unwrap();
        let r = p.render(OutputTarget::Overlay);
        assert!(r.visible);
        assert_eq!(r.lines, vec!["line 1"]);
        assert_eq!(r.revision, 1);
    }

    #[test]
    fn stale_revisions_are_rejected() {
        let mut p = ProgramState::new("e".into());
        p.take(item(2), 0, 0).unwrap();
        assert_eq!(
            p.take(item(2), 0, 0).err().unwrap().code(),
            "stale_revision"
        );
        assert_eq!(
            p.navigate(Navigation::Next, 0).err().unwrap().code(),
            "stale_revision"
        );
    }

    #[test]
    fn lock_blocks_replacement_but_not_blank_or_navigation() {
        let mut p = ProgramState::new("e".into());
        p.take(item(3), 0, 0).unwrap();
        p.set_locked(true);
        let rev = p.revision();
        assert_eq!(
            p.take(item(1), 0, rev).err().unwrap().code(),
            "program_locked"
        );
        assert_eq!(p.clear(rev).err().unwrap().code(), "program_locked");
        assert!(p.navigate(Navigation::Next, rev).unwrap());
        p.blank();
        assert!(!p.render(OutputTarget::Projector).visible);
        p.restore().unwrap();
        assert_eq!(p.render(OutputTarget::Projector).lines, vec!["line 1"]);
    }

    #[test]
    fn navigation_stops_at_the_ends_without_bumping() {
        let mut p = ProgramState::new("e".into());
        p.take(item(2), 0, 0).unwrap();
        let rev = p.revision();
        assert!(!p.navigate(Navigation::Previous, rev).unwrap());
        assert_eq!(p.revision(), rev);
        assert!(p.navigate(Navigation::To { index: 1 }, rev).unwrap());
        assert!(!p.navigate(Navigation::Next, rev + 1).unwrap());
        assert!(p.navigate(Navigation::To { index: 9 }, rev + 1).is_err());
    }

    #[test]
    fn blank_keeps_content_and_render_leaks_nothing_when_blank() {
        let mut p = ProgramState::new("e".into());
        p.take(item(1), 0, 0).unwrap();
        p.blank();
        let r = p.render(OutputTarget::Overlay);
        assert!(!r.visible && r.lines.is_empty() && r.meta.is_none() && r.kind.is_none());
        assert!(p.snapshot().content.is_some());
        let json = serde_json::to_value(&r).unwrap();
        let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 7, "public payload grew unexpectedly: {keys:?}");
    }

    #[test]
    fn styles_are_per_output_and_validated() {
        let mut p = ProgramState::new("e".into());
        let mut style = OutputStyle::OVERLAY_DEFAULT;
        style.font_scale = 9.0;
        assert!(p.set_style(OutputTarget::Overlay, style, 0).is_err());
        style.font_scale = 1.5;
        p.set_style(OutputTarget::Overlay, style, 0).unwrap();
        assert_eq!(p.render(OutputTarget::Overlay).style.font_scale, 1.5);
        assert_eq!(
            p.render(OutputTarget::Projector).style,
            OutputStyle::PROJECTOR_DEFAULT
        );
    }

    #[test]
    fn hidden_meta_is_not_sent() {
        let mut p = ProgramState::new("e".into());
        let mut style = OutputStyle::OVERLAY_DEFAULT;
        style.show_meta = false;
        p.set_style(OutputTarget::Overlay, style, 0).unwrap();
        p.take(item(1), 0, 1).unwrap();
        assert!(p.render(OutputTarget::Overlay).meta.is_none());
        assert!(p.render(OutputTarget::Projector).meta.is_some());
    }
}
