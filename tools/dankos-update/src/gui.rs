use crate::progress::{parse_error, parse_progress};
use iced::theme::Palette;
use iced::widget::{
    button, column, container, image, mouse_area, progress_bar, row, scrollable, text,
};
use iced::{Alignment, Border, Color, Element, Length, Size, Task, Theme};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;

const OBSIDIAN: Color = Color::from_rgb(7.0 / 255.0, 7.0 / 255.0, 8.0 / 255.0);
const PANEL: Color = Color::from_rgb(19.0 / 255.0, 19.0 / 255.0, 20.0 / 255.0);
const SURFACE: Color = Color::from_rgb(32.0 / 255.0, 32.0 / 255.0, 33.0 / 255.0);
const BORDER: Color = Color::from_rgb(45.0 / 255.0, 47.0 / 255.0, 52.0 / 255.0);
const TEXT: Color = Color::from_rgb(250.0 / 255.0, 250.0 / 255.0, 250.0 / 255.0);
const MUTED: Color = Color::from_rgb(160.0 / 255.0, 164.0 / 255.0, 171.0 / 255.0);
const CYAN: Color = Color::from_rgb(60.0 / 255.0, 200.0 / 255.0, 210.0 / 255.0);
const DANGER: Color = Color::from_rgb(224.0 / 255.0, 82.0 / 255.0, 82.0 / 255.0);

const LOGO: &[u8] = include_bytes!("../assets/dankos-logo.png");
const ICON_UPDATE: &[u8] = include_bytes!("../assets/icon-update.png");
const ICON_ROLLBACK: &[u8] = include_bytes!("../assets/icon-rollback.png");
const ICON_DONE: &[u8] = include_bytes!("../assets/icon-done.png");
const ICON_ERROR: &[u8] = include_bytes!("../assets/icon-error.png");
const ICON_CLOSE: &[u8] = include_bytes!("../assets/icon-close.png");
const ICON_DETAILS: &[u8] = include_bytes!("../assets/icon-details.png");
const ICON_SNAPSHOT: &[u8] = include_bytes!("../assets/icon-snapshot.png");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Idle,
    Updating,
    Done,
    Error,
    Rollback,
}

#[derive(Debug, Clone)]
enum Message {
    Update,
    Rollback,
    ToggleDetails,
    Drag,
    Close,
    Line(String),
    Finished(i32),
    Tick,
}

#[derive(Debug, Clone)]
struct Step {
    id: String,
    label: String,
    done: bool,
}

struct UpdaterApp {
    immutable: bool,
    screen: Screen,
    busy: bool,
    headline: String,
    detail: String,
    error_code: Option<String>,
    steps: Vec<Step>,
    log: String,
    details_open: bool,
    rollback_mode: bool,
    rx: Option<Receiver<Message>>,
}

impl UpdaterApp {
    fn new(immutable: bool, screen: Option<Screen>) -> Self {
        let mut app = Self {
            immutable,
            screen: Screen::Idle,
            busy: false,
            headline: "Ready to update".into(),
            detail: "A restore point is saved before anything changes.".into(),
            error_code: None,
            steps: Vec::new(),
            log: String::new(),
            details_open: false,
            rollback_mode: false,
            rx: None,
        };
        if let Some(screen) = screen {
            app.seed(screen);
        }
        app
    }

    fn seed(&mut self, screen: Screen) {
        self.screen = screen;
        match screen {
            Screen::Idle => {}
            Screen::Updating => {
                self.busy = true;
                self.headline = "Updating DankOS".into();
                self.detail = "Saving a restore point".into();
                self.steps = vec![
                    step("snapshot", "Saving a restore point", false),
                    step("packages", "Updating system packages", false),
                    step("apps", "Updating apps", false),
                    step("boot", "Preparing the next boot", false),
                ];
                self.log = "Saving a restore point\nUsing the signed DankOS repo".into();
            }
            Screen::Done => {
                self.headline = "Update complete".into();
                self.detail = "Reboot to finish if the updater asks for one.".into();
                self.steps = vec![
                    step("snapshot", "Saving a restore point", true),
                    step("packages", "Updating system packages", true),
                    step("apps", "Updating apps", true),
                    step("boot", "Preparing the next boot", true),
                ];
            }
            Screen::Error => {
                self.headline = "Update failed".into();
                self.detail = "Package update failed".into();
                self.error_code = Some("DANKOS-UPD-PACMAN".into());
                self.details_open = true;
                self.steps = vec![
                    step("snapshot", "Saving a restore point", true),
                    step("packages", "Updating system packages", false),
                ];
                self.log = "DANKOS-UPD-PACMAN: Package update failed".into();
            }
            Screen::Rollback => {
                self.busy = true;
                self.rollback_mode = true;
                self.headline = "Rolling back".into();
                self.detail = "Restoring the previous system".into();
                self.steps = vec![
                    step("find", "Finding the last restore point", true),
                    step("restore", "Restoring the previous system", false),
                    step("boot", "Preparing the next boot", false),
                ];
            }
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Update => self.start("--apply", false),
            Message::Rollback => self.start("--rollback", true),
            Message::ToggleDetails => {
                self.details_open = !self.details_open;
                Task::none()
            }
            Message::Drag => iced::window::latest().and_then(iced::window::drag),
            Message::Close => iced::window::latest().and_then(iced::window::close),
            Message::Line(line) => {
                self.ingest(&line);
                Task::none()
            }
            Message::Tick => {
                let mut pending = Vec::new();
                if let Some(rx) = &self.rx {
                    while let Ok(msg) = rx.try_recv() {
                        pending.push(msg);
                    }
                }
                for msg in pending {
                    let _ = self.update(msg);
                }
                Task::none()
            }
            Message::Finished(code) => {
                self.busy = false;
                self.rx = None;
                if code == 0 {
                    self.screen = Screen::Done;
                    self.headline = if self.rollback_mode {
                        "Rollback ready".into()
                    } else {
                        "Update complete".into()
                    };
                    self.detail = "Reboot if the updater asks for one.".into();
                    for step in &mut self.steps {
                        step.done = true;
                    }
                } else {
                    self.screen = Screen::Error;
                    if self.error_code.is_none() {
                        self.error_code = Some(if self.rollback_mode {
                            "DANKOS-UPD-ROLLBACK".into()
                        } else {
                            "DANKOS-UPD-FAILED".into()
                        });
                    }
                    if self.headline != "Update failed" && self.headline != "Rollback failed" {
                        self.headline = if self.rollback_mode {
                            "Rollback failed".into()
                        } else {
                            "Update failed".into()
                        };
                    }
                }
                Task::none()
            }
        }
    }

    fn ingest(&mut self, line: &str) {
        if !self.log.is_empty() {
            self.log.push('\n');
        }
        self.log.push_str(&clean_log_line(line));
        if let Some((id, label)) = parse_progress(line) {
            self.detail = label.clone();
            if let Some(existing) = self
                .steps
                .iter_mut()
                .find(|step| step.id == id && !step.done)
            {
                existing.label = label;
            } else {
                for step in &mut self.steps {
                    step.done = true;
                }
                self.steps.push(Step {
                    id,
                    label,
                    done: false,
                });
            }
            return;
        }
        if let Some((code, message)) = parse_error(line) {
            self.error_code = Some(code);
            self.detail = message;
            self.headline = if self.rollback_mode {
                "Rollback failed".into()
            } else {
                "Update failed".into()
            };
        }
    }

    fn start(&mut self, mode: &str, rollback: bool) -> Task<Message> {
        if self.busy {
            return Task::none();
        }
        self.busy = true;
        self.rollback_mode = rollback;
        self.screen = if rollback {
            Screen::Rollback
        } else {
            Screen::Updating
        };
        self.headline = if rollback {
            "Rolling back".into()
        } else {
            "Updating DankOS".into()
        };
        self.detail = "Starting".into();
        self.error_code = None;
        self.steps.clear();
        self.log.clear();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let immutable = self.immutable;
        let mode = mode.to_string();
        thread::spawn(move || {
            let helper = helper_path();
            let mut cmd = if nix_root() {
                let mut c = Command::new(&helper);
                c.arg("--privileged");
                c
            } else {
                let mut c = Command::new("pkexec");
                c.arg(&helper).arg("--privileged");
                c
            };
            if immutable {
                cmd.args(["--edition", "immutable"]);
            } else {
                cmd.args(["--edition", "regular"]);
            }
            cmd.arg(&mode)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());
            match cmd.spawn() {
                Ok(mut child) => {
                    if let Some(stdout) = child.stdout.take() {
                        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                            let _ = tx.send(Message::Line(line));
                        }
                    }
                    if let Some(stderr) = child.stderr.take() {
                        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                            let _ = tx.send(Message::Line(line));
                        }
                    }
                    let code = child.wait().ok().and_then(|s| s.code()).unwrap_or(1);
                    let _ = tx.send(Message::Finished(code));
                }
                Err(err) => {
                    let _ = tx.send(Message::Line(format!("ERROR DANKOS-UPD-HELPER {err}")));
                    let _ = tx.send(Message::Finished(1));
                }
            }
        });
        Task::none()
    }

    fn view(&self) -> Element<'_, Message> {
        let chrome = mouse_area(
            container(
                row![
                    image(image::Handle::from_bytes(LOGO)).width(28).height(28),
                    text(if self.immutable {
                        "DankOS Immutable"
                    } else {
                        "DankOS Updater"
                    })
                    .size(15)
                    .color(TEXT),
                    iced::widget::space::horizontal(),
                    button(
                        image(image::Handle::from_bytes(ICON_CLOSE))
                            .width(14)
                            .height(14)
                    )
                    .on_press(Message::Close)
                    .style(chrome_button)
                    .padding(8),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([12, 16])
            .width(Length::Fill)
            .style(|_| panel_style()),
        )
        .on_press(Message::Drag);

        let body = match self.screen {
            Screen::Idle => self.idle_view(),
            Screen::Updating | Screen::Rollback => self.progress_view(),
            Screen::Done => self.done_view(),
            Screen::Error => self.error_view(),
        };

        container(column![chrome, body].spacing(0))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| window_style())
            .into()
    }

    fn idle_view(&self) -> Element<'_, Message> {
        column![
            image(image::Handle::from_bytes(LOGO)).width(84).height(84),
            text("Keep DankOS current").size(28).color(TEXT),
            text(&self.detail).size(15).color(MUTED),
            action_card(
                ICON_UPDATE,
                "Update now",
                "Save a restore point, then update the whole system.",
                Message::Update,
                true,
            ),
            action_card(
                ICON_ROLLBACK,
                "Roll back last update",
                "Return to the restore point from the last update.",
                Message::Rollback,
                false,
            ),
        ]
        .spacing(16)
        .padding(28)
        .align_x(Alignment::Center)
        .into()
    }

    fn progress_view(&self) -> Element<'_, Message> {
        let total = self.steps.len().max(1) as f32;
        let done = self.steps.iter().filter(|step| step.done).count() as f32;
        let value = if self.busy {
            (done / total).clamp(0.08, 0.92)
        } else {
            1.0
        };
        let mut steps = column![].spacing(10);
        let mut current_seen = false;
        for step in &self.steps {
            let current = !step.done && !current_seen;
            if current {
                current_seen = true;
            }
            steps = steps.push(step_row(step, current));
        }
        let details = details_block(self);
        column![
            text(&self.headline).size(26).color(TEXT),
            text(&self.detail).size(15).color(CYAN),
            progress_bar(0.0..=1.0, value).style(progress_style),
            steps,
            details,
        ]
        .spacing(16)
        .padding(28)
        .into()
    }

    fn done_view(&self) -> Element<'_, Message> {
        column![
            image(image::Handle::from_bytes(ICON_DONE))
                .width(64)
                .height(64),
            text(&self.headline).size(28).color(TEXT),
            text(&self.detail).size(15).color(MUTED),
            action_card(
                ICON_ROLLBACK,
                "Roll back last update",
                "Use this if the new system does not feel right.",
                Message::Rollback,
                false,
            ),
            details_block(self),
        ]
        .spacing(16)
        .padding(28)
        .align_x(Alignment::Center)
        .into()
    }

    fn error_view(&self) -> Element<'_, Message> {
        let code = self
            .error_code
            .clone()
            .unwrap_or_else(|| "DANKOS-UPD-FAILED".into());
        column![
            image(image::Handle::from_bytes(ICON_ERROR))
                .width(64)
                .height(64),
            text(&self.headline).size(28).color(TEXT),
            container(text(code).size(14).color(DANGER))
                .padding([6, 12])
                .style(|_| error_chip()),
            text(&self.detail).size(15).color(MUTED),
            action_card(
                ICON_UPDATE,
                "Try again",
                "Start the same action after checking the error code.",
                if self.rollback_mode {
                    Message::Rollback
                } else {
                    Message::Update
                },
                true,
            ),
            details_block(self),
        ]
        .spacing(16)
        .padding(28)
        .align_x(Alignment::Center)
        .into()
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        iced::time::every(std::time::Duration::from_millis(100)).map(|_| Message::Tick)
    }

    fn title(&self) -> String {
        if self.immutable {
            "DankOS Immutable Updater".into()
        } else {
            "DankOS Updater".into()
        }
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "DankOS".to_string(),
            Palette {
                background: OBSIDIAN,
                text: TEXT,
                primary: CYAN,
                success: CYAN,
                warning: MUTED,
                danger: DANGER,
            },
        )
    }
}

fn step(id: &str, label: &str, done: bool) -> Step {
    Step {
        id: id.into(),
        label: label.into(),
        done,
    }
}

fn action_card<'a>(
    icon: &'static [u8],
    title: &'a str,
    body: &'a str,
    message: Message,
    primary: bool,
) -> Element<'a, Message> {
    button(
        row![
            image(image::Handle::from_bytes(icon)).width(36).height(36),
            column![
                text(title)
                    .size(18)
                    .color(if primary { OBSIDIAN } else { TEXT }),
                text(body)
                    .size(13)
                    .color(if primary { OBSIDIAN } else { MUTED }),
            ]
            .spacing(4),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    )
    .on_press(message)
    .padding(16)
    .width(Length::Fill)
    .style(move |_, status| action_style(primary, status))
    .into()
}

fn step_row(step: &Step, current: bool) -> Element<'_, Message> {
    let icon = if step.done { ICON_DONE } else { ICON_SNAPSHOT };
    let color = if current { CYAN } else { MUTED };
    container(
        row![
            image(image::Handle::from_bytes(icon)).width(22).height(22),
            text(&step.label).size(15).color(color),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(|_| surface_style())
    .into()
}

fn details_block(app: &UpdaterApp) -> Element<'_, Message> {
    let label = if app.details_open {
        "Hide details"
    } else {
        "Show details"
    };
    let toggle = button(
        row![
            image(image::Handle::from_bytes(ICON_DETAILS))
                .width(12)
                .height(12),
            text(label).size(13).color(CYAN),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleDetails)
    .style(chrome_button)
    .padding(0);

    if app.details_open {
        column![
            toggle,
            container(scrollable(text(&app.log).size(12).color(MUTED)).height(120))
                .padding(12)
                .width(Length::Fill)
                .style(|_| surface_style()),
        ]
        .spacing(8)
        .into()
    } else {
        toggle.into()
    }
}

fn window_style() -> container::Style {
    container::Style {
        background: Some(OBSIDIAN.into()),
        text_color: Some(TEXT),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

fn panel_style() -> container::Style {
    container::Style {
        background: Some(PANEL.into()),
        ..Default::default()
    }
}

fn surface_style() -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        border: Border {
            color: BORDER,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

fn error_chip() -> container::Style {
    container::Style {
        background: Some(SURFACE.into()),
        border: Border {
            color: DANGER,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn action_style(primary: bool, status: button::Status) -> button::Style {
    let background = if primary { CYAN } else { SURFACE };
    let hover = if primary {
        Color::from_rgb(90.0 / 255.0, 214.0 / 255.0, 222.0 / 255.0)
    } else {
        Color::from_rgb(42.0 / 255.0, 42.0 / 255.0, 44.0 / 255.0)
    };
    button::Style {
        background: Some(
            match status {
                button::Status::Hovered | button::Status::Pressed => hover,
                _ => background,
            }
            .into(),
        ),
        text_color: if primary { OBSIDIAN } else { TEXT },
        border: Border {
            color: if primary { CYAN } else { BORDER },
            width: 1.0,
            radius: 14.0.into(),
        },
        ..Default::default()
    }
}

fn chrome_button(_theme: &Theme, _status: button::Status) -> button::Style {
    button::Style {
        background: None,
        text_color: MUTED,
        ..Default::default()
    }
}

fn progress_style(_theme: &Theme) -> progress_bar::Style {
    progress_bar::Style {
        background: SURFACE.into(),
        bar: CYAN.into(),
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
    }
}

fn clean_log_line(line: &str) -> String {
    if let Some((_, label)) = parse_progress(line) {
        return label;
    }
    if let Some((code, message)) = parse_error(line) {
        return format!("{code}: {message}");
    }
    line.to_string()
}

fn helper_path() -> String {
    let installed = "/usr/lib/dankos/dankos-update";
    if std::path::Path::new(installed).is_file() {
        installed.to_string()
    } else {
        std::env::current_exe()
            .ok()
            .map(|path| path.to_string_lossy().into_owned())
            .unwrap_or_else(|| "dankos-update".into())
    }
}

fn nix_root() -> bool {
    crate::sys::is_root()
}

pub fn parse_screen(value: &str) -> Option<Screen> {
    match value {
        "idle" => Some(Screen::Idle),
        "updating" => Some(Screen::Updating),
        "done" => Some(Screen::Done),
        "error" => Some(Screen::Error),
        "rollback" => Some(Screen::Rollback),
        _ => None,
    }
}

pub fn run_gui(immutable: bool, screen: Option<Screen>) -> i32 {
    let boot = move || UpdaterApp::new(immutable, screen);
    match iced::application(boot, UpdaterApp::update, UpdaterApp::view)
        .title(UpdaterApp::title)
        .theme(UpdaterApp::theme)
        .window_size(Size::new(720.0, 620.0))
        .decorations(false)
        .centered()
        .subscription(UpdaterApp::subscription)
        .run()
    {
        Ok(()) => 0,
        Err(err) => {
            eprintln!("error: {err}");
            1
        }
    }
}
