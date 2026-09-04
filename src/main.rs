use regex::Regex;
use tui_input::Input;
use tui_input::backend::crossterm::EventHandler;
use crossterm::event::{
    self, Event, KeyCode, KeyEvent,
    KeyEventKind, KeyModifiers
};
use ratatui::{
    style::{Stylize, Style, Modifier, Color},
    text::Line,
    widgets::{Block, Paragraph, Borders, Cell, Row, Table},
    layout::{Layout, Constraint, Rect},
    DefaultTerminal, Frame,
};
use reg2ex::task::{
    TaskManager, Task, Expectation,
    MatchMode, Difficulty,
    get_prebuilt_tasks
};
use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "reg2ex", version)]
struct Args {
    /// Shuffle the task order
    #[arg(short, long)]
    shuffle: bool,
}

fn main() -> color_eyre::Result<()> {
    let args = Args::parse();

    color_eyre::install()?;
    let terminal = ratatui::init();

    let task_manager = TaskManager::new(get_prebuilt_tasks(), args.shuffle);
    let result = App::new(task_manager).run(terminal);

    ratatui::restore();
    result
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

#[derive(Debug)]
pub enum AppMode {
    Normal,
    SelectingTask
}

/// The main application which holds the state and logic of the application.
#[derive(Debug)]
pub struct App {
    /// Is the application running?
    running: bool,
    input: Input,
    task_manager: TaskManager,
    app_mode: AppMode,
    current_task: Task,
    selected_task: Option<Task>
}

impl App {
    /// Construct a new instance of [`App`].
    pub fn new(mut task_manager: TaskManager) -> Self {
        let first_task = task_manager.next_task().clone();

        Self {
            running: true,
            input: Input::default(),
            task_manager,
            app_mode: AppMode::Normal,
            current_task: first_task,
            selected_task: None,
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
        task: &Task
    ) {

        let task_number_title = Line::from(format!("Task #{}", task.id))
            .left_aligned();

        let difficulty_color = match task.difficulty {
            Difficulty::Easy   => Color::Green,
            Difficulty::Medium => Color::Yellow,
            Difficulty::Hard   => Color::Red
        };

        let difficulty_title = Line::from(task.difficulty.to_string())
            .fg(difficulty_color)
            .right_aligned();

        let block = Block::default()
            .title_top(task_number_title)
            .title_top(difficulty_title)
            .borders(Borders::ALL)
            .border_style(Style::default().fg(difficulty_color));

        let task_description = Paragraph::new(task.description.clone())
            .block(block)
            .style(Style::default());

        frame.render_widget(task_description, area);
    }

    fn handle_pattern_input_box(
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
        let help_message = Paragraph::new("[CTRL-C] Clear/Exit    [CTRL-P] Find task    [CTRL-N] Next task")
            .style(Style::default());

        frame.render_widget(help_message, area);
    }

    fn handle_test_cases(
        &self,
        frame: &mut Frame,
        area: Rect,
        re: &Option<Regex>,
        task: &Task
    ) -> usize {
        let mut rows = Vec::<Row>::new();
        let mut num_pass = 0;
        for case in &task.test_cases {
            let mut row = vec![Cell::from(case.test_string.clone())];
            row.push(Cell::from(case.expectation.to_string()));

            if let Some(re) = re {
                let actual = detect_actual_expectation(re, &case.test_string);

                let actual_cell = Cell::from(actual.to_string());
                if case.is_pass(&actual) {
                    num_pass += 1;
                    row.push(actual_cell.fg(Color::Green))
                } else {
                    row.push(actual_cell.fg(Color::Red))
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
                Constraint::Ratio(1, 3),
                Constraint::Ratio(1, 3),
                Constraint::Ratio(1, 3)
            ],
        )
        .header(header)
        .block(
            Block::default()
                .borders(Borders::ALL),
        );

        frame.render_widget(table, area);

        num_pass
    }

    fn handle_normal_mode(&self, frame: &mut Frame, task: &Task) {
        let vertical_chunks = Layout::vertical([
            Constraint::Length(5), // 2 lines for borders + 3 lines for description
            Constraint::Min(0),
            Constraint::Length(3), // 2 lines for borders + 1 line for pattern
            Constraint::Length(1)
        ])
        .split(frame.area());

        self.draw_task_description(
            frame,
            vertical_chunks[0],
            task
        );

        let re = Regex::new(self.input.value());
        match &re {
            Ok(_) => self.handle_pattern_input_box(frame, vertical_chunks[2], Color::White),
            Err(_) => self.handle_pattern_input_box(frame, vertical_chunks[2], Color::Red)
        }

        let num_pass = self.handle_test_cases(
            frame,
            vertical_chunks[1],
            &re.ok(),
            task
        );

        if num_pass == task.test_cases.len() {
            self.handle_pattern_input_box(frame, vertical_chunks[2], Color::Green);
        }

        self.draw_help_message(frame, vertical_chunks[3]);
    }

    fn handle_task_select_input(
        &self,
        frame: &mut Frame,
        area: Rect,
        color: Color
    ) {
        let task_select_input = Paragraph::new(self.input.value())
            .block(Block::default()
                .borders(Borders::ALL)
                .title("Task ID")
            )
            .fg(color);

        frame.render_widget(task_select_input, area);

        let cursor = self.input.visual_cursor();
        frame.set_cursor_position((
            area.x + 1 + cursor as u16,
            area.y + 1,
        ));
    }

    fn handle_selecting_task_mode(&mut self, frame: &mut Frame) {
        let vertical_chunks = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(5),
            Constraint::Min(0),
            Constraint::Length(1)
        ])
        .split(frame.area());

        if let Some(task) = self.input
            .value()
            .parse::<usize>()
            .ok()
            .and_then(|task_id| self.task_manager.get_task(task_id))
        {
            self.selected_task = Some(task.clone());

            self.handle_task_select_input(frame, vertical_chunks[0], Color::Green);

            let difficulty_color = match task.difficulty {
                Difficulty::Easy   => Color::Green,
                Difficulty::Medium => Color::Yellow,
                Difficulty::Hard   => Color::Red
            };

            let difficulty_title = Line::from(task.difficulty.to_string())
                .fg(difficulty_color)
                .right_aligned();

            let task_description = Paragraph::new(task.description.clone())
                .block(Block::new()
                    .borders(Borders::ALL)
                    .title_top("Description")
                    .title_top(difficulty_title)
                )
                .fg(difficulty_color);

            frame.render_widget(task_description, vertical_chunks[1]);

            let mut rows = Vec::<Row>::new();
            for case in &task.test_cases {
                let mut row = vec![Cell::from(case.test_string.clone())];
                row.push(Cell::from(case.expectation.to_string()));
                rows.push(Row::new(row));
            }

            let header = Row::new(["TEST STRINGS", "EXPECTED"])
                .style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                );

            let table = Table::new(
                rows,
                [
                    Constraint::Ratio(1, 2),
                    Constraint::Ratio(1, 2),
                ],
            )
                .header(header)
                .block(
                    Block::default()
                        .borders(Borders::ALL),
                );
            frame.render_widget(table, vertical_chunks[2]);

        } else {
            self.selected_task = None;

            if self.input.value().is_empty() {
                self.handle_task_select_input(frame, vertical_chunks[0], Color::White);
            } else {
                self.handle_task_select_input(frame, vertical_chunks[0], Color::Red);
            }
        }

        let help_message = Paragraph::new(
            "[CTRL-C] Clear/Exit    [ESC/CTRL-P] Back to Normal    [ENTER] Select task"
        )
        .style(Style::default());

        frame.render_widget(help_message, vertical_chunks[3]);
    }

    /// Renders the user interface.
    ///
    /// This is where you add new widgets. See the following resources for more information:
    ///
    /// - <https://docs.rs/ratatui/latest/ratatui/widgets/index.html>
    /// - <https://github.com/ratatui/ratatui/tree/main/ratatui-widgets/examples>
    fn render(&mut self, frame: &mut Frame) {
        match &self.app_mode {
            AppMode::Normal        => self.handle_normal_mode(frame, &self.current_task),
            AppMode::SelectingTask => self.handle_selecting_task_mode(frame)
        }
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

    fn switch_to(&mut self, mode: AppMode) {
        self.app_mode = mode;
        self.input.reset();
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
                if matches!(self.app_mode, AppMode::Normal) {
                    self.current_task = self.task_manager
                        .next_task()
                        .clone();
                }

                self.input.reset();
            },
            (KeyModifiers::CONTROL, KeyCode::Char('p')) => {
                match &self.app_mode {
                    AppMode::Normal        => self.switch_to(AppMode::SelectingTask),
                    AppMode::SelectingTask => self.switch_to(AppMode::Normal)
                };
            },
            (_, KeyCode::Esc) => {
                if matches!(self.app_mode, AppMode::SelectingTask) {
                    self.switch_to(AppMode::Normal);
                }
            },
            (_, KeyCode::Enter) => {
                if let Some(task) = &self.selected_task {
                    self.current_task = task.clone();
                    self.selected_task = None;
                    self.switch_to(AppMode::Normal);
                }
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
