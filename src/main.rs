use std::fmt;
use rand::RngExt;
use regex::Regex;
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{
    style::{Stylize, Style, Modifier, Color},
    text::Line,
    widgets::{Block, Paragraph, Borders, Cell, Row, Table},
    layout::{Layout, Direction, Constraint, Rect},
    DefaultTerminal, Frame,
};

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;
    let terminal = ratatui::init();
    let tasks = vec![
        Task {
            description: "This is task #1".to_owned(),
            test_cases: vec![
                TestCase {
                    test_string: "abc".to_owned(),
                    expectation: Expectation::Match(MatchMode::All)
                },
                TestCase {
                    test_string: "xyz".to_owned(),
                    expectation: Expectation::Match(MatchMode::All)
                }
            ]
        },
        Task {
            description: "This is task #2".to_owned(),
            test_cases: vec![
                TestCase {
                    test_string: "ABC".to_owned(),
                    expectation: Expectation::Match(MatchMode::All)
                },
                TestCase {
                    test_string: "XYZ".to_owned(),
                    expectation: Expectation::Match(MatchMode::All)
                }
            ]
        }
    ];
    let result = App::new(tasks).run(terminal);
    ratatui::restore();
    result
}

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
            Expectation::Capture(groups) => write!(f, "CAPTURE: {}", groups.join(", ")),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestCase {
    test_string: String,
    expectation: Expectation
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

pub fn detect_actual_expectation(re: &Regex, text: &str) -> Expectation {
    let Some(caps) = re.captures(text) else {
        return Expectation::Skip;
    };

    if re.captures_len() > 1 {
        let groups: Vec<String> = caps
            .iter()
            .skip(1) // Skip $0 (full match)
            .map(|m| {
                // If an optional group didn't match (e.g. `(b)?`), return ""
                m.map(|mat| mat.as_str().to_string()).unwrap_or_default()
            })
            .collect();

        return Expectation::Capture(groups);
    }

    let full_match = caps.get(0).unwrap();
    if full_match.start() == 0 && full_match.end() == text.len() {
        Expectation::Match(MatchMode::All)
    } else {
        Expectation::Match(MatchMode::Any)
    }
}

#[derive(Debug, Clone)]
pub struct Task {
    description: String,
    test_cases: Vec<TestCase>
}

/// The main application which holds the state and logic of the application.
#[derive(Debug, Default)]
pub struct App {
    /// Is the application running?
    running: bool,
    input: Input,
    tasks: Vec<Task>,
    current_task_idx: usize,
}

impl App {
    /// Construct a new instance of [`App`].
    pub fn new(tasks: Vec<Task>) -> Self {
        let mut rng = rand::rng();
        let current_task_idx = rng.random_range(0..tasks.len());

        Self {
            running: true,
            input: Input::default(),
            tasks,
            current_task_idx,
        }
    }

    /// Run the application's main loop.
    pub fn run(mut self, mut terminal: DefaultTerminal) -> color_eyre::Result<()> {
        self.running = true;
        while self.running {
            terminal.draw(|frame| self.render(frame))?;
            self.handle_crossterm_events()?;
        }

        Ok(())
    }

    fn draw_task_description(
        &self,
        frame: &mut Frame,
        area: Rect,
        description: impl Into<String>,
    ) {
        let task_description = Paragraph::new(description.into())
            .block(
                Block::default()
                    .title("Task")
                    .borders(Borders::ALL)
            )
            .style(Style::default());

        frame.render_widget(task_description, area);
    }

    fn handle_input_box(
        &self,
        frame: &mut Frame,
        area: Rect,
        color: Color
    ) {
        let input_box = Paragraph::new(self.input.value())
            .block(
                Block::default()
                    .title("Pattern")
                    .borders(Borders::ALL),
            )
            .style(Style::default())
            .fg(color);

        frame.render_widget(input_box, area);

        let cursor = self.input.visual_cursor();

        frame.set_cursor_position((
            area.x + 1 + cursor as u16,
            area.y + 1,
        ));

    }

    fn draw_help_message(&self, frame: &mut Frame, area: Rect) {
        let help_message = Paragraph::new("[CTRL-C] Clear/Exit    [CTRL-N] Next task")
            .style(Style::default());

        frame.render_widget(help_message, area);
    }

    fn handle_test_cases(
        &self,
        frame: &mut Frame,
        area: Rect,
        re: &Option<Regex>,
        test_cases: &Vec<TestCase>
    ) -> bool {
        let mut rows = Vec::<Row>::new();
        let mut num_pass = 0;
        for case in test_cases {
            let mut row = vec![Cell::from(case.test_string.clone())];
            row.push(Cell::from(case.expectation.to_string()));

            if let Some(re) = re {
                let actual = detect_actual_expectation(re, &case.test_string);
                let is_pass = case.is_pass(&actual);

                if is_pass {
                    num_pass += 1;
                    row.push(
                        Cell::from(actual.to_string())
                            .fg(Color::Green)
                    )
                } else {
                    row.push(
                        Cell::from(actual.to_string())
                            .fg(Color::Red)
                    )
                }
            }

            rows.push(Row::new(row));
        }

        let header = Row::new(["TEST STRINGS", "EXPECTED", "ACTUAL"])
            .style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            );

        let table = Table::new(
            rows,
            [
                Constraint::Percentage(40),
                Constraint::Length(30),
                Constraint::Min(30),
            ],
        )
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL),
        );

        frame.render_widget(table, area);

        num_pass == test_cases.len()
    }

    /// Renders the user interface.
    ///
    /// This is where you add new widgets. See the following resources for more information:
    ///
    /// - <https://docs.rs/ratatui/latest/ratatui/widgets/index.html>
    /// - <https://github.com/ratatui/ratatui/tree/main/ratatui-widgets/examples>
    fn render(&mut self, frame: &mut Frame) {
        let vertical_chunks = Layout::vertical([
            Constraint::Length(5), // 2 lines for borders + 3 lines for description
            Constraint::Min(0),
            Constraint::Length(3), // 2 lines for borders + 1 line for pattern
            Constraint::Length(1)
        ])
        .split(frame.area());

        let current_task = &self.tasks[self.current_task_idx];

        self.draw_task_description(
            frame,
            vertical_chunks[0],
            current_task.description.clone()
        );

        let re = Regex::new(self.input.value());
        match &re {
            Ok(_) => self.handle_input_box(frame, vertical_chunks[2], Color::White),
            Err(_) => self.handle_input_box(frame, vertical_chunks[2], Color::Red)
        }

        let re = re.ok();

        let is_passed = self.handle_test_cases(
            frame,
            vertical_chunks[1],
            &re,
            &current_task.test_cases
        );

        if is_passed {
            self.handle_input_box(frame, vertical_chunks[2], Color::Green);
        }

        self.draw_help_message(frame, vertical_chunks[3]);
    }


    /// Reads the crossterm events and updates the state of [`App`].
    ///
    /// If your application needs to perform work in between handling events, you can use the
    /// [`event::poll`] function to check if there are any events available with a timeout.
    fn handle_crossterm_events(&mut self) -> color_eyre::Result<()> {
        match event::read()? {
            // it's important to check KeyEventKind::Press to avoid handling key release events
            Event::Key(key) if key.kind == KeyEventKind::Press => self.on_key_press_event(key),
            Event::Mouse(_) => {}
            Event::Resize(_, _) => {}
            _ => {}
        }
        Ok(())
    }

    /// Handles the key events and updates the state of [`App`].
    fn on_key_press_event(&mut self, key: KeyEvent) {
        match (key.modifiers, key.code) {
            (KeyModifiers::CONTROL, KeyCode::Char('c')) => {
                if !self.input.value().is_empty() {
                    self.input.reset();
                } else {
                    self.quit()
                }
            },
            (KeyModifiers::CONTROL, KeyCode::Char('n')) => {
                let mut rng = rand::rng();
                self.current_task_idx = rng.random_range(0..self.tasks.len());
                self.input.reset();
            },
            _ => {
                self.input.handle_event(&crossterm::event::Event::Key(key));
            }
        }
    }

    /// Set running to false to quit the application.
    fn quit(&mut self) {
        self.running = false;
    }
}
