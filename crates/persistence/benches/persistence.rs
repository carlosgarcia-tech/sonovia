//! Manual persistence benchmark.
//!
//! Run with:
//!
//! ```bash
//! cargo bench -p sonovia-persistence --bench persistence
//! ```
//!
//! It uses a hand-rolled harness instead of Criterion so the project keeps its
//! MSRV and dependency budget. Peak RSS is read from `/proc/self/status` when
//! available; the timing and fragment counts are always printed.

use std::time::Instant;

use sonovia_domain::{
    AudiobookStore, BookRecord, ChapterRecord, DocumentFormat, EngineChoice, RenderStamp, VoiceId,
};
use sonovia_persistence::SqliteStore;

const FRAGMENTS: usize = 10_000;
const AUDIO_BYTES: usize = 1_024;

fn main() {
    let store = SqliteStore::open_in_memory().expect("in-memory store");
    let book_id = store.upsert_book(&book()).expect("book");
    let chapter_id = store.upsert_chapter(book_id, &chapter()).expect("chapter");
    let texts = fragment_texts();

    let started = Instant::now();
    let fragments = store
        .sync_fragments(chapter_id, &texts)
        .expect("sync fragments");
    let insert = started.elapsed();

    let audio = vec![0u8; AUDIO_BYTES];
    let stamp = RenderStamp::new(EngineChoice::Edge, VoiceId::spanish_default());
    let started = Instant::now();
    for fragment in &fragments {
        if store.claim_fragment(fragment.id, 1).expect("claim") {
            store
                .mark_validated(fragment.id, &audio, Some(750), &stamp)
                .expect("validate");
        }
    }
    let write = started.elapsed();

    let started = Instant::now();
    let persisted = store.fragments(chapter_id).expect("read fragments");
    let read = started.elapsed();
    assert_eq!(persisted.len(), FRAGMENTS);

    println!("fragments: {FRAGMENTS}");
    println!("insert_ms: {}", insert.as_millis());
    println!("claim_and_validate_ms: {}", write.as_millis());
    println!("read_ms: {}", read.as_millis());
    println!(
        "persisted_audio_mib: {:.2}",
        (FRAGMENTS * AUDIO_BYTES) as f64 / (1024.0 * 1024.0)
    );
    report_peak_memory();
}

fn fragment_texts() -> Vec<String> {
    (0..FRAGMENTS)
        .map(|index| {
            format!(
                "Fragmento {index}. Texto de prueba con suficientes palabras para medir \
                 la persistencia incremental de un audiolibro."
            )
        })
        .collect()
}

fn report_peak_memory() {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return;
    };
    if let Some(line) = status.lines().find(|line| line.starts_with("VmHWM:")) {
        println!("peak_rss: {}", line.trim_start_matches("VmHWM:").trim());
    }
}

fn book() -> BookRecord {
    BookRecord {
        path: "/tmp/benchmark.epub".to_owned(),
        format: DocumentFormat::Epub,
        title: Some("Benchmark".to_owned()),
        authors: vec!["Sonovia".to_owned()],
        language: Some("es".to_owned()),
        publisher: None,
    }
}

fn chapter() -> ChapterRecord {
    ChapterRecord {
        index: 1,
        parser_id: "epub:benchmark".to_owned(),
        title: "Benchmark".to_owned(),
        level: 1,
        text: "texto segmentado en fragmentos".to_owned(),
    }
}
