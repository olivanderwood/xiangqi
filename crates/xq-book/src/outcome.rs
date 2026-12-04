//! Outcome-based grading for endgame lessons (plan §5.5).
//!
//! Centipawn thresholds cannot grade endgames: in a won endgame many
//! moves all keep the win (delta 0 cp, but one mates in 5 and another
//! in 15), and in a drawn endgame a 20 cp slip can turn a draw into a
//! loss. So an endgame move is graded by the **result after the move**
//! (win / draw / loss, from the learner's point of view) plus the
//! **distance to mate** (DTM, in moves) while winning:
//!
//! * kept the win and shortened (or held) the DTM → Best;
//! * kept the win but lengthened the DTM → Good (a little) / Acceptable
//!   (a lot); let the win slip to a draw → Inaccurate; to a loss →
//!   Blunder;
//! * in a drawn lesson: kept the draw (or improved to a win) → Best;
//!   let it slip to a loss → Blunder;
//! * in a lost lesson: improved to a draw → Good, to a win → Best;
//!   still lost but delayed the mate → Good, same distance →
//!   Acceptable, hastened it → Inaccurate.
//!
//! The outcome comes from the book tree itself — never from a live
//! engine (the book IS Pikafish): a leaf's `end` verdict, a mate
//! `score_cp`, or a minimax over the children (the side to move picks
//! the best outcome for themselves). `gen-book` writes an `end` on
//! every leaf, so a generated endgame tree always resolves; a
//! hand-written tree that does not resolve grades as `None` and the
//! Tutor falls back to the plain book grade.
//!
//! The engine is the referee for the *repetition* rule only (plan
//! §5.5): Pikafish already plays by the Asian rule, and its scores —
//! stored in the book at generation time — already account for it.
//! The app's own repetition rule is not consulted here.

use crate::schema::{BookNode, Verdict};
use xq_core::analysis::Grade;
use xq_core::eval::MATE;
use xq_core::game::GameResult;
use xq_core::types::Color;

/// The result of a position, from the learner's point of view.
/// `dtm_moves` is the distance to mate in moves, when the result is
/// a forced win/loss and that distance is known (from a mate score
/// or from a leaf note like "Chiếu hết (M3)").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Win { dtm_moves: Option<u32> },
    Draw,
    Loss { dtm_moves: Option<u32> },
}

impl Outcome {
    /// Rank for the minimax: the learner maximises, the opponent
    /// minimises. Loss < Draw < Win.
    fn rank(&self) -> u8 {
        match self {
            Outcome::Loss { .. } => 0,
            Outcome::Draw => 1,
            Outcome::Win { .. } => 2,
        }
    }

    /// Vietnamese word for the result (the Learn screen's complete
    /// card shows this instead of a centipawn chip).
    #[must_use]
    pub fn label_vi(self) -> &'static str {
        match self {
            Outcome::Win { .. } => "thắng",
            Outcome::Draw => "hòa",
            Outcome::Loss { .. } => "thua",
        }
    }

    /// "Thắng (M5)" / "Hòa" / "Thua (M4)": the verdict with the
    /// distance to mate when known.
    #[must_use]
    pub fn describe_vi(self) -> String {
        match self {
            Outcome::Win { dtm_moves: Some(n) } => format!("Thắng (chiếu hết trong {n} nước)"),
            Outcome::Win { dtm_moves: None } => "Thắng".to_string(),
            Outcome::Draw => "Hòa".to_string(),
            Outcome::Loss { dtm_moves: Some(n) } => format!("Thua (bị chiếu hết trong {n} nước)"),
            Outcome::Loss { dtm_moves: None } => "Thua".to_string(),
        }
    }
}

/// "M3" (or "M12") inside a leaf note such as "Đỏ chiếu hết (M3)"
/// — the mate distance `gen-book` writes in `verdict_for`.
/// Returns the number of moves, or `None` when the note has no mate
/// distance.
#[must_use]
pub fn mate_moves_in_note(note: &str) -> Option<u32> {
    let bytes = note.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'M' {
            let mut j = i + 1;
            let mut n: u32 = 0;
            let mut digits = 0;
            while j < bytes.len() && bytes[j].is_ascii_digit() {
                n = n
                    .saturating_mul(10)
                    .saturating_add(u32::from(bytes[j] - b'0'));
                j += 1;
                digits += 1;
            }
            if digits > 0 {
                return Some(n);
            }
        }
        i += 1;
    }
    None
}

/// Outcome of a leaf verdict, from the learner's point of view.
fn outcome_of_verdict(verdict: Verdict, note_vi: &str, learner: Color) -> Outcome {
    let dtm = mate_moves_in_note(note_vi);
    match (verdict, learner) {
        (Verdict::RedBetter, Color::Red) | (Verdict::BlackBetter, Color::Black) => {
            Outcome::Win { dtm_moves: dtm }
        }
        (Verdict::RedBetter, Color::Black) | (Verdict::BlackBetter, Color::Red) => {
            Outcome::Loss { dtm_moves: dtm }
        }
        (Verdict::Equal, _) => Outcome::Draw,
    }
}

/// Is `score_cp` a forced mate (the `MATE - 500` band `gen-book`
/// uses)? Returns the mate distance in moves from the mover's point
/// of view: positive = the mover mates in that many moves.
fn mate_moves_of_score(score_cp: i32) -> Option<i32> {
    if score_cp >= MATE - 500 {
        Some(((MATE - score_cp + 1) / 2).max(1))
    } else if score_cp <= -MATE + 500 {
        Some(-((MATE + score_cp + 1) / 2).max(1))
    } else {
        None
    }
}

/// Outcome of the position AFTER the move that reached `node`,
/// from the learner's point of view. `side_to_move` is the side to
/// move at that position (the mover's opponent). `None` when the
/// tree under `node` does not decide the result.
#[must_use]
pub fn outcome_of_node(node: &BookNode, side_to_move: Color, learner: Color) -> Option<Outcome> {
    // A leaf verdict decides the position outright.
    if let Some(end) = &node.end {
        return Some(outcome_of_verdict(end.verdict, &end.note_vi, learner));
    }
    // A mate score decides it too: the mover (the side that is NOT
    // to move here) forces mate.
    if let Some(score) = node.score_cp {
        if let Some(mate_in) = mate_moves_of_score(score) {
            let mover = side_to_move.opposite();
            let dtm = mate_in.unsigned_abs();
            return Some(if mate_in > 0 {
                if mover == learner {
                    Outcome::Win {
                        dtm_moves: Some(dtm),
                    }
                } else {
                    Outcome::Loss {
                        dtm_moves: Some(dtm),
                    }
                }
            } else if mover == learner {
                Outcome::Loss {
                    dtm_moves: Some(dtm),
                }
            } else {
                Outcome::Win {
                    dtm_moves: Some(dtm),
                }
            });
        }
    }
    // Otherwise the side to move picks the best outcome for
    // themselves over the children; an undecided child leaves the
    // whole node undecided.
    if node.next.is_empty() {
        return None;
    }
    let mut outcomes: Vec<Outcome> = Vec::with_capacity(node.next.len());
    for child in &node.next {
        outcomes.push(outcome_of_node(child, side_to_move.opposite(), learner)?);
    }
    if side_to_move == learner {
        outcomes.into_iter().max_by_key(Outcome::rank)
    } else {
        outcomes.into_iter().min_by_key(Outcome::rank)
    }
}

/// Outcome of the current position, from the learner's point of
/// view: the side to move picks the best outcome for themselves
/// among `children`. `None` when there are no children or the tree
/// does not decide the result.
#[must_use]
pub fn outcome_of_children(
    children: &[BookNode],
    side_to_move: Color,
    learner: Color,
) -> Option<Outcome> {
    if children.is_empty() {
        return None;
    }
    let mut outcomes: Vec<Outcome> = Vec::with_capacity(children.len());
    for child in children {
        outcomes.push(outcome_of_node(child, side_to_move.opposite(), learner)?);
    }
    if side_to_move == learner {
        outcomes.into_iter().max_by_key(Outcome::rank)
    } else {
        outcomes.into_iter().min_by_key(Outcome::rank)
    }
}

/// Outcome of a finished game, from the learner's point of view.
/// `None` for a game still in progress.
#[must_use]
pub fn outcome_of_result(result: GameResult, learner: Color) -> Option<Outcome> {
    match result {
        GameResult::RedWins(_) => Some(if learner == Color::Red {
            Outcome::Win { dtm_moves: Some(0) }
        } else {
            Outcome::Loss { dtm_moves: Some(0) }
        }),
        GameResult::BlackWins(_) => Some(if learner == Color::Black {
            Outcome::Win { dtm_moves: Some(0) }
        } else {
            Outcome::Loss { dtm_moves: Some(0) }
        }),
        GameResult::Draw(_) => Some(Outcome::Draw),
        GameResult::Ongoing => None,
    }
}

/// Grade one endgame move from the outcome before it and the outcome
/// after it (plan §5.5). See the module docs for the rules.
#[must_use]
pub fn grade_endgame_move(before: Outcome, after: Outcome) -> Grade {
    use Outcome::{Draw, Loss, Win};
    match (before, after) {
        (Win { dtm_moves: b }, Win { dtm_moves: a }) => match (b, a) {
            // Kept the win and the mate is no further away: Best —
            // including when the distance is unknown (no evidence
            // the win got slower).
            (Some(b), Some(a)) if a > b + 2 => Grade::Acceptable,
            (Some(b), Some(a)) if a > b => Grade::Good,
            _ => Grade::Best,
        },
        (Win { .. }, Draw) => Grade::Inaccurate,
        (Win { .. }, Loss { .. }) => Grade::Blunder,
        (Draw, Win { .. } | Draw) => Grade::Best,
        (Draw, Loss { .. }) => Grade::Blunder,
        (Loss { .. }, Win { .. }) => Grade::Best,
        (Loss { .. }, Draw) => Grade::Good,
        (Loss { dtm_moves: b }, Loss { dtm_moves: a }) => match (b, a) {
            (Some(b), Some(a)) if a > b => Grade::Good,
            (Some(b), Some(a)) if a == b => Grade::Acceptable,
            (Some(_), Some(_)) => Grade::Inaccurate,
            _ => Grade::Acceptable,
        },
    }
}

/// Vietnamese explanation for an outcome-graded move.
#[must_use]
pub fn explain_endgame_grade(before: Outcome, after: Outcome, grade: Grade) -> String {
    match grade {
        Grade::Best => match (before, after) {
            (Outcome::Win { .. }, Outcome::Win { dtm_moves: Some(n) }) => {
                format!("Giữ thế thắng, rút ngắn đường chiếu hết còn {n} nước.")
            }
            (Outcome::Draw, Outcome::Win { .. }) => {
                "Nước hay: từ thế hòa thành thế thắng.".to_string()
            }
            (Outcome::Loss { .. }, Outcome::Win { .. }) => {
                "Nước hay: lật ngược thế thua thành thế thắng.".to_string()
            }
            _ => format!("Đúng: giữ được kết quả {}.", after.label_vi()),
        },
        Grade::Good => match (before, after) {
            (Outcome::Win { .. }, Outcome::Win { .. }) => {
                "Vẫn thắng, nhưng đường chiếu hết dài ra.".to_string()
            }
            (Outcome::Loss { .. }, Outcome::Draw) => "Cải thiện: từ thua thành hòa.".to_string(),
            (Outcome::Loss { .. }, Outcome::Loss { .. }) => {
                "Vẫn thua, nhưng kéo dài được thêm.".to_string()
            }
            _ => "Vẫn giữ được kết quả.".to_string(),
        },
        Grade::Acceptable => "Vẫn giữ được kết quả, nhưng có nước tốt hơn.".to_string(),
        Grade::Inaccurate => match (before, after) {
            (Outcome::Win { .. }, Outcome::Draw) => "Để tuột thế thắng thành hòa.".to_string(),
            (Outcome::Loss { .. }, Outcome::Loss { .. }) => {
                "Vẫn thua, lại còn bị chiếu hết nhanh hơn.".to_string()
            }
            _ => "Nước không chính xác: kết quả xấu đi.".to_string(),
        },
        Grade::Blunder => match (before, after) {
            (Outcome::Win { .. }, Outcome::Loss { .. }) => {
                "Sai lầm: để tuột thế thắng thành thua.".to_string()
            }
            (Outcome::Draw, Outcome::Loss { .. }) => {
                "Sai lầm: để tuột thế hòa thành thua.".to_string()
            }
            _ => "Sai lầm: kết quả xấu đi.".to_string(),
        },
        Grade::Book => "Đúng sách.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{End, Verdict};

    fn node(mv: &str, score_cp: Option<i32>, end: Option<End>, next: Vec<BookNode>) -> BookNode {
        BookNode {
            mv: mv.to_string(),
            note_vi: None,
            next,
            weight: 1.0,
            main: false,
            trap: false,
            source_ref: None,
            end,
            score_cp,
        }
    }

    fn end(verdict: Verdict, note_vi: &str) -> End {
        End {
            verdict,
            note_vi: note_vi.to_string(),
        }
    }

    #[test]
    fn mate_moves_in_note_parses_m_numbers() {
        assert_eq!(mate_moves_in_note("Đỏ chiếu hết (M3)"), Some(3));
        assert_eq!(
            mate_moves_in_note("Pikafish: Đen chiếu hết (M12)"),
            Some(12)
        );
        assert_eq!(mate_moves_in_note("Pikafish: cân bằng"), None);
        assert_eq!(mate_moves_in_note("Đỏ hơn 1.5 tốt"), None);
    }

    #[test]
    fn leaf_verdict_maps_to_learner_outcome() {
        let n = node(
            "x",
            None,
            Some(end(Verdict::RedBetter, "Đỏ chiếu hết (M2)")),
            vec![],
        );
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Red),
            Some(Outcome::Win { dtm_moves: Some(2) })
        );
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Black),
            Some(Outcome::Loss { dtm_moves: Some(2) })
        );
        let n = node("x", None, Some(end(Verdict::Equal, "hòa")), vec![]);
        assert_eq!(
            outcome_of_node(&n, Color::Red, Color::Red),
            Some(Outcome::Draw)
        );
    }

    #[test]
    fn mate_score_maps_to_learner_outcome() {
        // Mover (Red) mates in 3: score from the mover's view.
        let n = node("x", Some(MATE - 5), None, vec![]);
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Red),
            Some(Outcome::Win { dtm_moves: Some(3) })
        );
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Black),
            Some(Outcome::Loss { dtm_moves: Some(3) })
        );
        // Mover is mated in 2 (negative mate score).
        let n = node("x", Some(-(MATE - 3)), None, vec![]);
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Red),
            Some(Outcome::Loss { dtm_moves: Some(2) })
        );
    }

    #[test]
    fn minimax_picks_worst_for_learner_when_opponent_moves() {
        // Node with two children: one leaf Red wins, one leaf draw.
        // Opponent (Black) to move picks the draw.
        let win = node("a", None, Some(end(Verdict::RedBetter, "thắng")), vec![]);
        let draw = node("b", None, Some(end(Verdict::Equal, "hòa")), vec![]);
        let n = node("x", Some(100), None, vec![win, draw]);
        assert_eq!(
            outcome_of_node(&n, Color::Black, Color::Red),
            Some(Outcome::Draw)
        );
        // Learner (Red) to move picks the win.
        assert_eq!(
            outcome_of_node(&n, Color::Red, Color::Red),
            Some(Outcome::Win { dtm_moves: None })
        );
    }

    #[test]
    fn undecided_tree_is_none() {
        let n = node("x", Some(50), None, vec![]);
        assert_eq!(outcome_of_node(&n, Color::Black, Color::Red), None);
        assert_eq!(outcome_of_children(&[], Color::Red, Color::Red), None);
    }

    #[test]
    fn grade_win_kept_and_shortened_is_best() {
        let before = Outcome::Win { dtm_moves: Some(5) };
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: Some(3) }),
            Grade::Best
        );
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: Some(5) }),
            Grade::Best
        );
        // A little longer: Good; much longer: Acceptable.
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: Some(6) }),
            Grade::Good
        );
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: Some(9) }),
            Grade::Acceptable
        );
        // Unknown distance after the move: still a kept win.
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: None }),
            Grade::Best
        );
        // Unknown distance before the move: kept win, no evidence
        // it got slower.
        assert_eq!(
            grade_endgame_move(
                Outcome::Win { dtm_moves: None },
                Outcome::Win { dtm_moves: Some(3) }
            ),
            Grade::Best
        );
    }

    #[test]
    fn grade_win_slipped_is_inaccurate_or_blunder() {
        let before = Outcome::Win { dtm_moves: Some(4) };
        assert_eq!(grade_endgame_move(before, Outcome::Draw), Grade::Inaccurate);
        assert_eq!(
            grade_endgame_move(before, Outcome::Loss { dtm_moves: Some(2) }),
            Grade::Blunder
        );
    }

    #[test]
    fn grade_draw_kept_is_best_draw_lost_is_blunder() {
        assert_eq!(
            grade_endgame_move(Outcome::Draw, Outcome::Draw),
            Grade::Best
        );
        assert_eq!(
            grade_endgame_move(Outcome::Draw, Outcome::Win { dtm_moves: Some(6) }),
            Grade::Best
        );
        assert_eq!(
            grade_endgame_move(Outcome::Draw, Outcome::Loss { dtm_moves: Some(3) }),
            Grade::Blunder
        );
    }

    #[test]
    fn grade_loss_improved_or_delayed() {
        let before = Outcome::Loss { dtm_moves: Some(3) };
        assert_eq!(
            grade_endgame_move(before, Outcome::Win { dtm_moves: Some(5) }),
            Grade::Best
        );
        assert_eq!(grade_endgame_move(before, Outcome::Draw), Grade::Good);
        assert_eq!(
            grade_endgame_move(before, Outcome::Loss { dtm_moves: Some(5) }),
            Grade::Good
        );
        assert_eq!(
            grade_endgame_move(before, Outcome::Loss { dtm_moves: Some(3) }),
            Grade::Acceptable
        );
        assert_eq!(
            grade_endgame_move(before, Outcome::Loss { dtm_moves: Some(1) }),
            Grade::Inaccurate
        );
    }

    #[test]
    fn outcome_describe_vi_shows_mate_distance() {
        assert_eq!(
            Outcome::Win { dtm_moves: Some(5) }.describe_vi(),
            "Thắng (chiếu hết trong 5 nước)"
        );
        assert_eq!(Outcome::Draw.describe_vi(), "Hòa");
        assert_eq!(Outcome::Loss { dtm_moves: None }.describe_vi(), "Thua");
    }
}
