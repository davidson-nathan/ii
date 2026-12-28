use indicatif::{ProgressBar, ProgressStyle};
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::oneshot;

use crate::infra::ansi::{paint, Color};
use crate::infra::cursor::Cursor;
use crate::infra::progress::animations::LoadingAnimation;
use crate::infra::terminal::stdout_is_terminal;

const BRAILLE_FORWARD: &[&str] = &["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"];
const DOTS: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
const LINES: &[&str] = &["-", "\\", "|", "/"];
const MOON: &[&str] = &["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"];
const BAR: &[&str] = &["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
const TYPING: &[&str] = &["   ", ".  ", ".. ", "..."];
const PACMAN: &[&str] = &["ᗧ  ", "ᗣ. ", "ᗤ..", "ᗧ..."];
const SNAKE: &[&str] = &["▰▱▱▱", "▱▰▱▱", "▱▱▰▱", "▱▱▱▰"];
const MOVING_DOTS: &[&str] = &["●○○", "○●○", "○○●"];

#[derive(Clone, Copy, Debug)]
pub enum SpinnerType {
    ForwardBraille,
    Dots,
    Lines,
    Moon,
    Bar,
    Typing,
    Pacman,
    Snake,
    MovingDots,
}

#[derive(Clone, Copy, Debug)]
pub enum SpinnerTheme {
    Ocean,
    Ember,
    Mono,
}

impl SpinnerTheme {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Ocean => "ocean",
            Self::Ember => "ember",
            Self::Mono => "mono",
        }
    }
}

impl FromStr for SpinnerTheme {
    type Err = ();

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.to_lowercase().as_str() {
            "ocean" => Ok(Self::Ocean),
            "ember" => Ok(Self::Ember),
            "mono" => Ok(Self::Mono),
            _ => Err(()),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SpinnerOptions {
    pub spinner_type: SpinnerType,
    pub theme: SpinnerTheme,
    pub show_message: bool,
    pub tick_interval: Duration,
    pub min_message_interval: Duration,
}

impl Default for SpinnerOptions {
    fn default() -> Self {
        Self {
            spinner_type: SpinnerType::ForwardBraille,
            theme: SpinnerTheme::Ocean,
            show_message: true,
            // Calmer tick interval for less visual noise
            tick_interval: Duration::from_millis(150),
            // Longer message interval to prevent flashing
            min_message_interval: Duration::from_millis(500),
        }
    }
}

impl SpinnerOptions {
    pub fn for_loading_animation(animation: LoadingAnimation) -> Self {
        let resolved = match animation {
            LoadingAnimation::Random => {
                let choices = [
                    LoadingAnimation::Dots,
                    LoadingAnimation::Moon,
                    LoadingAnimation::Bar,
                    LoadingAnimation::Rainbow,
                    LoadingAnimation::Bouncing,
                    LoadingAnimation::Typing,
                    LoadingAnimation::Pacman,
                    LoadingAnimation::Snake,
                    LoadingAnimation::MovingDots,
                ];
                let idx = crate::infra::random::random_index(choices.len()).unwrap_or(0);
                choices[idx]
            }
            value => value,
        };

        match resolved {
            LoadingAnimation::Dots => Self {
                spinner_type: SpinnerType::Dots,
                ..Self::default()
            },
            LoadingAnimation::Moon => Self {
                spinner_type: SpinnerType::Moon,
                tick_interval: Duration::from_millis(150),
                theme: SpinnerTheme::Mono,
                ..Self::default()
            },
            LoadingAnimation::Bar => Self {
                spinner_type: SpinnerType::Bar,
                ..Self::default()
            },
            LoadingAnimation::Rainbow => Self {
                spinner_type: SpinnerType::Bar,
                theme: SpinnerTheme::Ember,
                ..Self::default()
            },
            LoadingAnimation::Bouncing => Self {
                spinner_type: SpinnerType::ForwardBraille,
                ..Self::default()
            },
            LoadingAnimation::Typing => Self {
                spinner_type: SpinnerType::Typing,
                tick_interval: Duration::from_millis(180),
                ..Self::default()
            },
            LoadingAnimation::Pacman => Self {
                spinner_type: SpinnerType::Pacman,
                tick_interval: Duration::from_millis(120),
                ..Self::default()
            },
            LoadingAnimation::Snake => Self {
                spinner_type: SpinnerType::Snake,
                tick_interval: Duration::from_millis(120),
                ..Self::default()
            },
            LoadingAnimation::MovingDots => Self {
                spinner_type: SpinnerType::MovingDots,
                ..Self::default()
            },
            LoadingAnimation::Random => Self::default(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum SpinnerOutcome {
    Success,
    Failure,
    Info,
    Clear,
}

#[derive(Debug)]
struct SpinnerState {
    last_message_update: Instant,
}

pub struct Spinner {
    pb: ProgressBar,
    options: SpinnerOptions,
    state: Mutex<SpinnerState>,
}

impl Spinner {
    pub fn start(message: impl Into<String>) -> Self {
        Self::start_with_options(message, SpinnerOptions::default())
    }

    pub fn start_with_options(message: impl Into<String>, options: SpinnerOptions) -> Self {
        let interactive = stdout_is_terminal() && crate::infra::terminal::progress_enabled();
        if interactive {
            Cursor::hide();
        }

        let pb = super::BarConfig::default().build();
        apply_spinner_style(&pb, options);
        if !interactive {
            pb.set_draw_target(indicatif::ProgressDrawTarget::hidden());
        }

        let spinner = Self {
            pb,
            options,
            state: Mutex::new(SpinnerState {
                last_message_update: Instant::now() - options.min_message_interval,
            }),
        };
        spinner.set_message_now(message);
        spinner
    }

    pub fn start_block(message: impl Into<String>, options: SpinnerOptions) -> SpinnerBlock {
        SpinnerBlock::new(Self::start_with_options(message, options))
    }

    pub fn set_message(&self, message: impl Into<String>) {
        if !self.options.show_message {
            return;
        }

        let now = Instant::now();
        let mut state = self.state.lock().expect("spinner state lock poisoned");
        if now.duration_since(state.last_message_update) >= self.options.min_message_interval {
            state.last_message_update = now;
            self.pb.set_message(self.style_message(message.into()));
        }
    }

    pub fn set_message_now(&self, message: impl Into<String>) {
        if !self.options.show_message {
            return;
        }
        let mut state = self.state.lock().expect("spinner state lock poisoned");
        state.last_message_update = Instant::now();
        self.pb.set_message(self.style_message(message.into()));
    }

    pub fn success(&self, message: impl Into<String>) {
        self.finish(SpinnerOutcome::Success, message.into());
    }

    pub fn fail(&self, message: impl Into<String>) {
        self.finish(SpinnerOutcome::Failure, message.into());
    }

    pub fn info(&self, message: impl Into<String>) {
        self.finish(SpinnerOutcome::Info, message.into());
    }

    pub fn clear(&self) {
        self.pb.finish_and_clear();
        // Show cursor again after spinner finishes
        if !self.pb.is_hidden() {
            Cursor::show();
        }
    }

    fn finish(&self, outcome: SpinnerOutcome, message: String) {
        // Show cursor again after spinner finishes
        if !self.pb.is_hidden() {
            Cursor::show();
        }

        match outcome {
            SpinnerOutcome::Success => self.pb.finish_with_message(self.style_success(message)),
            SpinnerOutcome::Failure => self.pb.finish_with_message(self.style_failure(message)),
            SpinnerOutcome::Info => self.pb.finish_with_message(self.style_message(message)),
            SpinnerOutcome::Clear => self.pb.finish_and_clear(),
        }
    }

    fn style_message(&self, message: String) -> String {
        let out = crate::cli::output::Output::new();
        if out.uses_ansi() && !out.theme().is_monochrome() {
            paint(message, message_color(self.options.theme))
        } else {
            message
        }
    }

    fn style_success(&self, message: String) -> String {
        let out = crate::cli::output::Output::new();
        if out.uses_ansi() && !out.theme().is_monochrome() {
            paint(message, success_color(self.options.theme))
        } else {
            message
        }
    }

    fn style_failure(&self, message: String) -> String {
        let out = crate::cli::output::Output::new();
        if out.uses_ansi() && !out.theme().is_monochrome() {
            paint(message, failure_color(self.options.theme))
        } else {
            message
        }
    }
}

pub fn spinner_style(options: SpinnerOptions) -> ProgressStyle {
    let template = if options.show_message {
        "{spinner} {msg}"
    } else {
        "{spinner}"
    };
    ProgressStyle::default_spinner()
        .template(template)
        .expect("spinner template must be valid")
        .tick_strings(tick_strings(options.spinner_type))
}

pub fn apply_spinner_style(pb: &ProgressBar, options: SpinnerOptions) {
    pb.set_style(spinner_style(options));
    pb.enable_steady_tick(options.tick_interval);
}

pub struct SpinnerBlock {
    spinner: Arc<Spinner>,
    stop_tx: Mutex<Option<oneshot::Sender<(SpinnerOutcome, String)>>>,
}

impl SpinnerBlock {
    fn new(spinner: Spinner) -> Self {
        let spinner = Arc::new(spinner);
        let (stop_tx, stop_rx) = oneshot::channel::<(SpinnerOutcome, String)>();

        if let Ok(handle) = Handle::try_current() {
            let spinner_clone = Arc::clone(&spinner);
            handle.spawn(async move {
                match stop_rx.await {
                    Ok((outcome, message)) => spinner_clone.finish(outcome, message),
                    Err(_) => spinner_clone.finish(SpinnerOutcome::Clear, String::new()),
                }
            });
        }

        Self {
            spinner,
            stop_tx: Mutex::new(Some(stop_tx)),
        }
    }

    pub fn spinner(&self) -> &Spinner {
        &self.spinner
    }

    pub fn success(self, message: impl Into<String>) {
        self.stop(SpinnerOutcome::Success, message.into());
    }

    pub fn fail(self, message: impl Into<String>) {
        self.stop(SpinnerOutcome::Failure, message.into());
    }

    pub fn info(self, message: impl Into<String>) {
        self.stop(SpinnerOutcome::Info, message.into());
    }

    fn stop(self, outcome: SpinnerOutcome, message: String) {
        if let Some(tx) = self
            .stop_tx
            .lock()
            .expect("spinner block lock poisoned")
            .take()
        {
            let _ = tx.send((outcome, message));
        } else {
            self.spinner.finish(outcome, message);
        }
    }
}

impl Drop for SpinnerBlock {
    fn drop(&mut self) {
        if let Some(tx) = self
            .stop_tx
            .lock()
            .expect("spinner block lock poisoned")
            .take()
        {
            let _ = tx.send((SpinnerOutcome::Clear, String::new()));
        }
    }
}

fn tick_strings(kind: SpinnerType) -> &'static [&'static str] {
    match kind {
        SpinnerType::ForwardBraille => BRAILLE_FORWARD,
        SpinnerType::Dots => DOTS,
        SpinnerType::Lines => LINES,
        SpinnerType::Moon => MOON,
        SpinnerType::Bar => BAR,
        SpinnerType::Typing => TYPING,
        SpinnerType::Pacman => PACMAN,
        SpinnerType::Snake => SNAKE,
        SpinnerType::MovingDots => MOVING_DOTS,
    }
}

fn message_color(theme: SpinnerTheme) -> Color {
    match theme {
        SpinnerTheme::Ocean => Color::Cyan,
        SpinnerTheme::Ember => Color::Yellow,
        SpinnerTheme::Mono => Color::White,
    }
}

fn success_color(theme: SpinnerTheme) -> Color {
    match theme {
        SpinnerTheme::Ocean => Color::Green,
        SpinnerTheme::Ember => Color::LightGreen,
        SpinnerTheme::Mono => Color::White,
    }
}

fn failure_color(theme: SpinnerTheme) -> Color {
    match theme {
        SpinnerTheme::Ocean => Color::Red,
        SpinnerTheme::Ember => Color::LightRed,
        SpinnerTheme::Mono => Color::White,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_theme_parses_current_values() {
        assert!(matches!(
            "ocean".parse::<SpinnerTheme>(),
            Ok(SpinnerTheme::Ocean)
        ));
        assert!(matches!(
            "EMBER".parse::<SpinnerTheme>(),
            Ok(SpinnerTheme::Ember)
        ));
        assert!(matches!(
            "mono".parse::<SpinnerTheme>(),
            Ok(SpinnerTheme::Mono)
        ));
        assert!("invalid".parse::<SpinnerTheme>().is_err());
    }

    #[test]
    fn spinner_theme_as_str_matches_config_values() {
        assert_eq!(SpinnerTheme::Ocean.as_str(), "ocean");
        assert_eq!(SpinnerTheme::Ember.as_str(), "ember");
        assert_eq!(SpinnerTheme::Mono.as_str(), "mono");
    }

    #[test]
    fn spinner_options_follow_loading_animation_mapping() {
        let moon = SpinnerOptions::for_loading_animation(LoadingAnimation::Moon);
        assert!(matches!(moon.spinner_type, SpinnerType::Moon));
        assert!(matches!(moon.theme, SpinnerTheme::Mono));
        assert_eq!(moon.tick_interval, Duration::from_millis(150));

        let rainbow = SpinnerOptions::for_loading_animation(LoadingAnimation::Rainbow);
        assert!(matches!(rainbow.spinner_type, SpinnerType::Bar));
        assert!(matches!(rainbow.theme, SpinnerTheme::Ember));

        let typing = SpinnerOptions::for_loading_animation(LoadingAnimation::Typing);
        assert!(matches!(typing.spinner_type, SpinnerType::Typing));
        assert_eq!(typing.tick_interval, Duration::from_millis(180));
    }

    #[test]
    fn spinner_options_default_matches_project_defaults() {
        let defaults = SpinnerOptions::default();
        assert!(matches!(defaults.spinner_type, SpinnerType::ForwardBraille));
        assert!(matches!(defaults.theme, SpinnerTheme::Ocean));
        assert!(defaults.show_message);
        assert_eq!(defaults.tick_interval, Duration::from_millis(150));
        assert_eq!(defaults.min_message_interval, Duration::from_millis(500));
    }
}
