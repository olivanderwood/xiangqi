//! `xq-book`: opening book (`openings.json`) + tutor.

pub mod game;
pub mod outcome;
pub mod schema;
pub mod tree;
pub mod tutor;

pub use game::BookWalker;
pub use outcome::{grade_endgame_move, Outcome};
pub use schema::{BookFile, BookNode, Lesson, LessonKind, Source};
pub use tutor::{direction_count, BookHint, LessonSummary, Tutor, TutorEvent};

use xq_core::Color;

#[derive(Debug)]
pub enum BookError {
    Json(serde_json::Error),
    Gzip(std::io::Error),
    Invalid(String),
}

impl std::fmt::Display for BookError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BookError::Json(e) => write!(f, "lỗi JSON sách khai cuộc: {e}"),
            BookError::Gzip(e) => write!(f, "lỗi giải nén sách khai cuộc: {e}"),
            BookError::Invalid(s) => write!(f, "sách khai cuộc không hợp lệ: {s}"),
        }
    }
}

impl std::error::Error for BookError {}

impl From<serde_json::Error> for BookError {
    fn from(e: serde_json::Error) -> Self {
        BookError::Json(e)
    }
}

impl From<std::io::Error> for BookError {
    fn from(e: std::io::Error) -> Self {
        BookError::Gzip(e)
    }
}

pub struct Book {
    pub lessons: Vec<Lesson>,
}

impl Book {
    /// Load the embedded book: the Red lessons (`openings-red.json`)
    /// plus the Black lessons (`openings-black.json`), merged in that
    /// order, plus the middlegame (`middlegame.json`) and endgame
    /// (`endgame.json`) lessons. The book is split in two because a
    /// single 41 MB `openings.json` exceeds what the GitHub API
    /// accepts for a push (2026-11-12, 12 Black lessons); each half
    /// is under the limit. `gen-book` writes both files from
    /// `lessons-src.json`. The middlegame/endgame files start empty
    /// (placeholders, 2026-12-02) — the book-generation agent fills
    /// them after Hieu approves the Phase 0 lists.
    ///
    /// Nén lúc build (2026-12-03): `build.rs` gzip 4 file JSON ra
    /// `OUT_DIR`; ở đây nhúng file `.gz` bằng `include_bytes!` rồi
    /// giải nén lúc chạy, để binary ở dưới cổng 90 MB. JSON trong
    /// `data/` vẫn là source of truth duy nhất.
    pub fn load_embedded() -> Result<Book, BookError> {
        let red = Self::load_gz(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/openings-red.json.gz"
        )))?;
        let black = Self::load_gz(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/openings-black.json.gz"
        )))?;
        let middlegame = Self::load_gz(include_bytes!(concat!(
            env!("OUT_DIR"),
            "/middlegame.json.gz"
        )))?;
        let endgame = Self::load_gz(include_bytes!(concat!(env!("OUT_DIR"), "/endgame.json.gz")))?;
        let mut lessons = red.lessons;
        lessons.extend(black.lessons);
        lessons.extend(middlegame.lessons);
        lessons.extend(endgame.lessons);
        Ok(Book { lessons })
    }

    /// Giải nén một file sách đã gzip (do `build.rs` sinh) rồi parse
    /// như `load_str`.
    fn load_gz(bytes: &[u8]) -> Result<Book, BookError> {
        use std::io::Read;
        let mut decoder = flate2::read::GzDecoder::new(bytes);
        let mut raw = Vec::new();
        decoder.read_to_end(&mut raw)?;
        let text = String::from_utf8(raw)
            .map_err(|e| BookError::Invalid(format!("sách đã nén không phải UTF-8 hợp lệ: {e}")))?;
        Self::load_str(&text)
    }

    pub fn load_str(text: &str) -> Result<Book, BookError> {
        let file: BookFile = serde_json::from_str(text)?;
        if file.schema_version != 1 {
            return Err(BookError::Invalid(format!(
                "schema_version phải là 1, gặp {}",
                file.schema_version
            )));
        }
        Ok(Book {
            lessons: file.lessons,
        })
    }

    #[must_use]
    pub fn by_learner(&self, c: Color) -> Vec<&Lesson> {
        self.lessons
            .iter()
            .filter(|l| l.learner.color() == c)
            .collect()
    }

    /// Lessons of one phase (`LessonKind`), in book order.
    #[must_use]
    pub fn by_kind(&self, kind: LessonKind) -> Vec<&Lesson> {
        self.lessons.iter().filter(|l| l.kind == kind).collect()
    }

    /// Lessons of one phase for one side (the lesson picker).
    #[must_use]
    pub fn by_learner_and_kind(&self, c: Color, kind: LessonKind) -> Vec<&Lesson> {
        self.lessons
            .iter()
            .filter(|l| l.learner.color() == c && l.kind == kind)
            .collect()
    }

    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<&Lesson> {
        self.lessons.iter().find(|l| l.id == id)
    }
}
