mod data;

pub use data::get_prebuilt_tasks;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Any,
    All
}

impl fmt::Display for MatchMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MatchMode::Any => write!(f, "MATCH (ANY)"),
            MatchMode::All => write!(f, "MATCH (ALL)"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expectation {
    Match(MatchMode),
    Skip,
    Capture(Vec<String>)
}


impl fmt::Display for Expectation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expectation::Skip => write!(f, "SKIP"),
            Expectation::Match(mode) => write!(f, "{mode}"),
            Expectation::Capture(groups) => write!(
                f,
                "CAPTURE: {}",
                groups.iter()
                    .map(|group| format!("\"{}\"", group))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    pub test_string: String,
    pub expectation: Expectation
}

impl TestCase {
    pub fn is_pass(&self, actual: &Expectation) -> bool {
        match (&self.expectation, actual) {
            (Expectation::Skip, Expectation::Skip) => true,
            (Expectation::Match(MatchMode::All), Expectation::Match(MatchMode::All)) => true,
            (Expectation::Match(MatchMode::Any), Expectation::Match(_)) => true,
            (Expectation::Capture(expected_groups), Expectation::Capture(actual_groups)) => {
                expected_groups == actual_groups
            }
            _ => false,
        }
    }
}


#[derive(Debug, Clone)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl fmt::Display for Difficulty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Difficulty::Easy => write!(f, "Easy"),
            Difficulty::Medium => write!(f, "Medium"),
            Difficulty::Hard => write!(f, "Hard"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    pub description: String,
    pub test_cases: Vec<TestCase>,
    pub difficulty: Difficulty
}
