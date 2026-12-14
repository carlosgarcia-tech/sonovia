//! Completes a stored book with the chapters that were never rendered.
//!
//! The store only holds chapters that went through a render, while the player
//! must keep offering every chapter of the source document.

use sonovia_domain::ChapterSummary;

use crate::player::{BookView, ChapterState, ChapterView};

/// Adds an empty row for every chapter of `outline` missing from `view`.
///
/// Stored rows are kept untouched and the result stays in reading order, so a
/// chapter rendered out of order never moves another one.
///
/// # Arguments
///
/// * `view` - Playlist built from the store. Its chapters are completed in
///   place, including the new rows without fragments or audio.
/// * `outline` - Chapters read from the source document, in reading order.
pub fn add_pending_chapters(view: &mut BookView, outline: &[ChapterSummary]) {
    let missing: Vec<ChapterView> = outline
        .iter()
        .filter(|summary| {
            view.chapters
                .iter()
                .all(|chapter| chapter.index != summary.index)
        })
        .map(pending_chapter)
        .collect();
    view.chapters.extend(missing);
    view.chapters.sort_by_key(|chapter| chapter.index);
}

/// Builds the placeholder row shown for a chapter without a render.
fn pending_chapter(summary: &ChapterSummary) -> ChapterView {
    ChapterView {
        index: summary.index,
        id: summary.id.clone(),
        title: summary.title.clone(),
        level: summary.level,
        fragments_total: 0,
        fragments_validated: 0,
        state: ChapterState::Empty,
        profile: None,
        track: None,
    }
}
