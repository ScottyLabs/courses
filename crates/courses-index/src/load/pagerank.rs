//! Compute PageRank from explicit prerequisite course codes, falling back to course codes in legacy prerequisite text. AND/OR alternatives each contribute one distinct edge; co-requisites and exclusions do not contribute edges.
//!
//! Each prereq reference inside course C's text adds an edge `C -> A` so rank flows from C toward its prereqs. A course referenced as a prereq by many downstream courses accumulates rank, which is the popularity and centrality signal we want as a tiebreaker for relevance.

use std::collections::HashMap;
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;
use tracing::debug;

use crate::doc::Course;

const DAMPING: f64 = 0.85;
const ITERATIONS: usize = 50;
const CONVERGENCE: f64 = 1e-7;

#[derive(Debug, Default, Serialize)]
pub struct PageRankResult {
    pub n_nodes: usize,
    pub n_edges: usize,
    pub iterations_run: usize,
    pub final_delta: f64,
}

pub fn compute_pagerank(courses: &mut [Course]) -> PageRankResult {
    let dependencies: Vec<_> = courses
        .iter()
        .map(|course| {
            course.prereq_codes.as_ref().map_or_else(
                || course.prereqs_text.clone().unwrap_or_default(),
                |codes| codes.join(" "),
            )
        })
        .collect();
    let (scores, result) = prerequisite_scores(
        courses
            .iter()
            .zip(&dependencies)
            .map(|(course, dependencies)| (course.code.as_str(), dependencies.as_str())),
    );
    for (course, score) in courses.iter_mut().zip(scores) {
        course.pagerank = score;
    }
    result
}

/// Shared by the legacy document loader and the SQLite catalog builder.
/// Input must contain one row per course code; output preserves input order.
pub(crate) fn prerequisite_scores<'a>(
    courses: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> (Vec<f32>, PageRankResult) {
    let courses: Vec<_> = courses.into_iter().collect();
    if courses.is_empty() {
        return (Vec::new(), PageRankResult::default());
    }
    let code_to_idx: HashMap<&str, usize> = courses
        .iter()
        .enumerate()
        .map(|(i, (code, _))| (*code, i))
        .collect();

    let mut out_edges: Vec<Vec<usize>> = vec![Vec::new(); courses.len()];
    let mut n_edges = 0usize;
    let re = code_regex();
    for (i, (_, text)) in courses.iter().enumerate() {
        let mut seen: Vec<usize> = Vec::new();
        for cap in re.find_iter(text) {
            let code = cap.as_str();
            let Some(&j) = code_to_idx.get(code) else {
                continue;
            };

            if i == j {
                continue;
            }

            if !seen.contains(&j) {
                seen.push(j);
            }
        }

        n_edges += seen.len();
        out_edges[i] = seen;
    }

    let n = courses.len();
    let mut rank: Vec<f64> = vec![1.0 / n as f64; n];
    let mut iterations_run = 0;
    let mut final_delta = 0.0;
    let teleport = (1.0 - DAMPING) / n as f64;

    for it in 0..ITERATIONS {
        iterations_run = it + 1;

        let mut next: Vec<f64> = vec![teleport; n];

        let mut dangling_sum = 0.0;
        for i in 0..n {
            if out_edges[i].is_empty() {
                dangling_sum += rank[i];
            } else {
                let share = DAMPING * rank[i] / out_edges[i].len() as f64;
                for &j in &out_edges[i] {
                    next[j] += share;
                }
            }
        }

        let dangling_share = DAMPING * dangling_sum / n as f64;
        for v in next.iter_mut() {
            *v += dangling_share;
        }

        let delta: f64 = next
            .iter()
            .zip(rank.iter())
            .map(|(a, b)| (a - b).abs())
            .sum();
        final_delta = delta;
        rank = next;

        if delta < CONVERGENCE {
            break;
        }
    }

    let result = PageRankResult {
        n_nodes: n,
        n_edges,
        iterations_run,
        final_delta,
    };

    debug!(
        n_nodes = result.n_nodes,
        n_edges = result.n_edges,
        iterations = result.iterations_run,
        delta = result.final_delta,
        "pagerank complete"
    );
    (rank.into_iter().map(|score| score as f32).collect(), result)
}

fn code_regex() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\b\d{2}-\d{3}\b").unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_distribution(scores: &[f32]) {
        assert!(scores.iter().all(|score| score.is_finite() && *score > 0.0));
        assert!((scores.iter().map(|score| f64::from(*score)).sum::<f64>() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn rank_flows_toward_prerequisites_through_a_chain() {
        let (scores, result) = prerequisite_scores([
            ("15-100", ""),
            ("15-200", "15-100"),
            ("15-300", "15-200"),
            ("21-100", ""),
        ]);
        assert_eq!(result.n_edges, 2);
        assert_distribution(&scores);
        assert!(scores[0] > scores[1] && scores[1] > scores[2]);
        assert_eq!(scores[2], scores[3]);
    }

    #[test]
    fn duplicate_self_and_unknown_references_do_not_add_edges() {
        let (scores, result) = prerequisite_scores([
            ("15-100", "15-100 or 99-999"),
            ("15-200", "15-100 and (15-100 or 99-999)"),
        ]);
        let (expected, _) = prerequisite_scores([("15-100", ""), ("15-200", "15-100")]);
        assert_eq!(result.n_edges, 1);
        assert_eq!(scores, expected);
        assert_distribution(&scores);
    }

    #[test]
    fn large_disconnected_catalog_stays_normalized() {
        let codes: Vec<_> = (0..10_000).map(|i| format!("course-{i}")).collect();
        let (scores, result) = prerequisite_scores(codes.iter().map(|code| (code.as_str(), "")));
        assert_eq!(result.n_nodes, 10_000);
        assert_eq!(result.n_edges, 0);
        assert_distribution(&scores);
    }

    #[test]
    fn cycles_and_disconnected_graphs_have_finite_normalized_scores() {
        for courses in [
            [("15-100", "15-200"), ("15-200", "15-100")],
            [("15-100", ""), ("15-200", "")],
        ] {
            let (scores, _) = prerequisite_scores(courses);
            assert_eq!(scores, vec![0.5, 0.5]);
            assert_distribution(&scores);
        }
        let (scores, _) = prerequisite_scores([("15-100", "")]);
        assert_eq!(scores, vec![1.0]);
        let (scores, result) = prerequisite_scores([]);
        assert!(scores.is_empty());
        assert_eq!(result.iterations_run, 0);
    }
}
