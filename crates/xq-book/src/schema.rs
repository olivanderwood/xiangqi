//! `openings.json` schema (§5.2).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Source {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct End {
    pub verdict: Verdict,
    pub note_vi: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    RedBetter,
    Equal,
    BlackBetter,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookNode {
    pub mv: String,
    #[serde(default)]
    pub note_vi: Option<String>,
    #[serde(default)]
    pub next: Vec<BookNode>,
    #[serde(default = "default_weight")]
    pub weight: f64,
    #[serde(default)]
    pub main: bool,
    #[serde(default)]
    pub trap: bool,
    #[serde(default)]
    pub source_ref: Option<usize>,
    #[serde(default)]
    pub end: Option<End>,
    /// Pikafish score of this move (centipawns, from the mover's
    /// perspective at the parent position — the same convention as the
    /// UCI MultiPV line scores). Written by `tools/gen-book` for EVERY
    /// node: the dataset is the book (Hieu, 2026-11-11), so the Tutor
    /// never calls a live engine for hints or grading — the same
    /// position always shows the same directions, scores and order.
    /// `None` only in hand-written books; `validate_book` requires it.
    #[serde(default)]
    pub score_cp: Option<i32>,
}

fn default_weight() -> f64 {
    1.0
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Lesson {
    pub id: String,
    pub name_vi: String,
    pub name_zh: String,
    pub learner: Learner,
    pub level: u8,
    pub summary_vi: String,
    /// Which phase of the game this lesson teaches (2026-12-02:
    /// middlegame + endgame modes, plan §6.2). `Opening` is the
    /// default, so the 37 opening lessons written before this field
    /// existed still parse unchanged.
    #[serde(default)]
    pub kind: LessonKind,
    /// The lesson's short goal, shown under its name on the Learn
    /// screen (e.g. "Tìm nước thắng Xe", "Giữ hòa", "Chiếu hết
    /// trong 3 nước"). Middlegame/endgame lessons need a goal;
    /// opening lessons have none (their `summary_vi` is the intro).
    #[serde(default)]
    pub goal_vi: Option<String>,
    /// Grade by the book line, not by engine scores (2026-12-03:
    /// Thất tinh tụ hội — the engine reports a wrong mate −8 for a
    /// drawn classic, so the lesson's tree IS the published solution
    /// line and every move on it grades Best; `gen-book` builds that
    /// tree from `solution_iccs` instead of growing it with the
    /// engine). `false` everywhere else; serde default so old books
    /// still parse.
    #[serde(default)]
    pub grade_by_line: bool,
    #[serde(default)]
    pub start_fen: Option<String>,
    #[serde(default = "default_max_plies")]
    pub max_plies: usize,
    pub sources: Vec<Source>,
    pub tree: Vec<BookNode>,
}

/// Which phase of the game a lesson teaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LessonKind {
    /// Opening study (the original 37 lessons).
    #[default]
    Opening,
    /// Middlegame tactics from real games (plan §4).
    Middlegame,
    /// Endgame study: winning/drawing results, graded by outcome
    /// (plan §5.5), not by centipawns.
    Endgame,
}

impl LessonKind {
    /// Vietnamese tab label for the lesson picker.
    #[must_use]
    pub fn label_vi(self) -> &'static str {
        match self {
            LessonKind::Opening => "Khai cuộc",
            LessonKind::Middlegame => "Trung cuộc",
            LessonKind::Endgame => "Tàn cuộc",
        }
    }
}

fn default_max_plies() -> usize {
    30
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Learner {
    Red,
    Black,
}

impl Learner {
    #[must_use]
    pub fn color(self) -> xq_core::Color {
        match self {
            Learner::Red => xq_core::Color::Red,
            Learner::Black => xq_core::Color::Black,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BookFile {
    pub schema_version: u32,
    pub lessons: Vec<Lesson>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An old lesson JSON (written before `kind` / `goal_vi`
    /// existed, 2026-12-02) must still parse: `kind` defaults to
    /// `Opening`, `goal_vi` to `None`.
    #[test]
    fn old_lesson_without_kind_and_goal_parses() {
        let text = r#"{
            "schema_version": 1,
            "lessons": [{
                "id": "r-old",
                "name_vi": "Bài cũ",
                "name_zh": "旧",
                "learner": "red",
                "level": 1,
                "summary_vi": "Bài viết trước khi có kind.",
                "sources": [],
                "tree": []
            }]
        }"#;
        let file: BookFile = serde_json::from_str(text).expect("sách cũ vẫn đọc được");
        let lesson = &file.lessons[0];
        assert_eq!(lesson.kind, LessonKind::Opening);
        assert_eq!(lesson.goal_vi, None);
        assert_eq!(lesson.max_plies, 30);
    }

    #[test]
    fn lesson_with_kind_and_goal_round_trips() {
        let text = r#"{
            "schema_version": 1,
            "lessons": [{
                "id": "eg-001",
                "name_vi": "Tàn cuộc mẫu",
                "name_zh": "残局",
                "learner": "red",
                "level": 2,
                "summary_vi": "Bài tàn cuộc.",
                "kind": "endgame",
                "goal_vi": "Giữ hòa",
                "start_fen": "4k4/9/9/9/9/9/9/9/9/4K4 w - - 0 1",
                "max_plies": 30,
                "sources": [],
                "tree": []
            }]
        }"#;
        let file: BookFile = serde_json::from_str(text).expect("parse được");
        let lesson = &file.lessons[0];
        assert_eq!(lesson.kind, LessonKind::Endgame);
        assert_eq!(lesson.goal_vi.as_deref(), Some("Giữ hòa"));
        assert_eq!(
            lesson.start_fen.as_deref(),
            Some("4k4/9/9/9/9/9/9/9/9/4K4 w - - 0 1")
        );
        // Serialising back keeps the new fields.
        let back = serde_json::to_string(&file).expect("ghi được");
        assert!(back.contains("\"kind\":\"endgame\""));
        assert!(back.contains("\"goal_vi\":\"Giữ hòa\""));
    }

    #[test]
    fn kind_labels_are_vietnamese() {
        assert_eq!(LessonKind::Opening.label_vi(), "Khai cuộc");
        assert_eq!(LessonKind::Middlegame.label_vi(), "Trung cuộc");
        assert_eq!(LessonKind::Endgame.label_vi(), "Tàn cuộc");
    }
}
