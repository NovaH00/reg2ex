mod data;
use rand::seq::SliceRandom;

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
        use Expectation::*;
        match self {
            Skip            => write!(f, "SKIP"),
            Match(mode)     => write!(f, "{mode}"),
            Capture(groups) => write!(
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
        use Expectation::*;
        match (&self.expectation, actual) {
            (Skip                    , Skip)                   => true,
            (Match(MatchMode::All)   , Match(MatchMode::All))  => true,
            (Match(MatchMode::Any)   , Match(_))               => true,
            (Capture(expected_groups), Capture(actual_groups)) => {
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
            Difficulty::Easy   => write!(f, "Easy"),
            Difficulty::Medium => write!(f, "Medium"),
            Difficulty::Hard   => write!(f, "Hard"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    // Practially we don't really need task id but
    // it makes grepping/finding a given task in a task list
    // easier since a task definition can span multiple lines
    // See `src/task/data.rs:get_prebuilt_tasks()`
    pub id: usize,
    pub description: String,
    pub test_cases: Vec<TestCase>,
    pub difficulty: Difficulty
}

#[derive(Debug, Clone, Default)]
pub struct TaskManager {
    tasks: Vec<Task>,
    current_task_idx: usize
}

impl TaskManager {
    pub fn new(mut tasks: Vec<Task>, shuffle_task: bool) -> Self {
        if shuffle_task {
            let mut rng = rand::rng();
            tasks.shuffle(&mut rng);
        }

        Self {
            tasks,
            current_task_idx: 0
        }
    }

    pub fn next_task(&mut self) -> &Task {
        // Modulo to prevent the index goes out of bound
        self.current_task_idx = (self.current_task_idx + 1) % self.tasks.len();
        &self.tasks[self.current_task_idx]
    }

    pub fn get_task(&self, task_id: usize) -> Option<&Task> {
        self.tasks
            .iter()
            .find(|e| e.id == task_id)
    }
}
