use rand::Rng;
use std::fmt::Display;
use std::io::Write;
use std::str::FromStr;
use std::time::{Duration, Instant};
use termion::{color, cursor};

use crate::infra::cursor::Cursor;

/// Available loading animation types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadingAnimation {
    Dots,
    Moon,
    Bar,
    Rainbow,
    Bouncing,
    Typing,
    Pacman,
    Snake,
    MovingDots,
    Random,
}

impl LoadingAnimation {
    /// Get all available animation types
    pub fn all() -> &'static [&'static str] {
        &[
            "dots",
            "moon",
            "bar",
            "rainbow",
            "bouncing",
            "typing",
            "pacman",
            "snake",
            "moving_dots",
            "random",
        ]
    }

    /// Get a random animation
    pub fn random() -> Self {
        let mut rng = rand::rng();
        let animations = [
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
        animations[rng.random_range(0..animations.len())]
    }

    /// Get the string representation
    pub fn as_str(&self) -> &'static str {
        match self {
            LoadingAnimation::Dots => "dots",
            LoadingAnimation::Moon => "moon",
            LoadingAnimation::Bar => "bar",
            LoadingAnimation::Rainbow => "rainbow",
            LoadingAnimation::Bouncing => "bouncing",
            LoadingAnimation::Typing => "typing",
            LoadingAnimation::Pacman => "pacman",
            LoadingAnimation::Snake => "snake",
            LoadingAnimation::MovingDots => "moving_dots",
            LoadingAnimation::Random => "random",
        }
    }
}

impl Display for LoadingAnimation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl FromStr for LoadingAnimation {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "dots" => Ok(LoadingAnimation::Dots),
            "moon" => Ok(LoadingAnimation::Moon),
            "bar" => Ok(LoadingAnimation::Bar),
            "rainbow" => Ok(LoadingAnimation::Rainbow),
            "bouncing" => Ok(LoadingAnimation::Bouncing),
            "typing" => Ok(LoadingAnimation::Typing),
            "pacman" => Ok(LoadingAnimation::Pacman),
            "snake" => Ok(LoadingAnimation::Snake),
            "moving_dots" => Ok(LoadingAnimation::MovingDots),
            "random" => Ok(LoadingAnimation::Random),
            _ => Err(()),
        }
    }
}

/// Loading animation executor (sync version)
pub struct LoadingAnimator {
    animation: LoadingAnimation,
}

impl LoadingAnimator {
    /// Create a new animator with the specified animation type
    pub fn new(animation: LoadingAnimation) -> Self {
        Self { animation }
    }

    /// Create a new animator with random animation
    pub fn random() -> Self {
        Self {
            animation: LoadingAnimation::random(),
        }
    }

    /// Show a loading animation for the specified duration (sync version)
    pub fn show<W: Write>(&self, writer: &mut W, message: &str, duration: u64) {
        // Hide cursor for animation
        let _ = Cursor::hide_to_io();
        self.show_with_completion(writer, message, duration, true);
        // Show cursor after animation
        let _ = Cursor::show_to_io();
    }

    /// Show a loading animation for the specified duration without printing "Completed!"
    pub fn show_silent<W: Write>(&self, writer: &mut W, message: &str, duration: u64) {
        // Hide cursor for animation
        let _ = Cursor::hide_to_io();
        self.show_with_completion(writer, message, duration, false);
        // Show cursor after animation
        let _ = Cursor::show_to_io();
    }

    /// Show a loading animation for the specified duration with optional completion message
    fn show_with_completion<W: Write>(
        &self,
        writer: &mut W,
        message: &str,
        duration: u64,
        show_completion: bool,
    ) {
        let animation = if self.animation == LoadingAnimation::Random {
            LoadingAnimation::random()
        } else {
            self.animation
        };

        match animation {
            LoadingAnimation::Dots => loading_dots(writer, message, duration, show_completion),
            LoadingAnimation::Moon => loading_moon(writer, message, duration, show_completion),
            LoadingAnimation::Bar => {
                loading_progress_bar(writer, message, duration, show_completion)
            }
            LoadingAnimation::Rainbow => {
                loading_rainbow_bar(writer, message, duration, show_completion)
            }
            LoadingAnimation::Bouncing => {
                loading_bouncing_dots(writer, message, duration, show_completion)
            }
            LoadingAnimation::Typing => {
                loading_typing_effect(writer, message, duration, show_completion)
            }
            LoadingAnimation::Pacman => loading_pacman(writer, message, duration, show_completion),
            LoadingAnimation::Snake => loading_snake(writer, message, duration, show_completion),
            LoadingAnimation::MovingDots => {
                loading_moving_dots(writer, message, duration, show_completion)
            }
            LoadingAnimation::Random => loading_dots(writer, message, duration, show_completion), // Fallback to dots
        }
    }
}

impl Default for LoadingAnimator {
    fn default() -> Self {
        Self::new(LoadingAnimation::MovingDots)
    }
}

/// Async loading animation executor
pub struct AsyncLoadingAnimator {
    animation: LoadingAnimation,
}

impl AsyncLoadingAnimator {
    /// Create a new async animator with the specified animation type
    pub fn new(animation: LoadingAnimation) -> Self {
        Self { animation }
    }

    /// Create a new async animator with random animation
    pub fn random() -> Self {
        Self {
            animation: LoadingAnimation::random(),
        }
    }

    /// Show a loading animation for the specified duration (async version)
    pub async fn show(&self, message: &str, duration: u64) {
        // Hide cursor for animation
        let _ = Cursor::hide_to_io();

        let animation = if self.animation == LoadingAnimation::Random {
            LoadingAnimation::random()
        } else {
            self.animation
        };

        match animation {
            LoadingAnimation::Dots => async_loading_dots(message, duration).await,
            LoadingAnimation::Moon => async_loading_moon(message, duration).await,
            LoadingAnimation::Bar => async_loading_progress_bar(message, duration).await,
            LoadingAnimation::Rainbow => async_loading_rainbow_bar(message, duration).await,
            LoadingAnimation::Bouncing => async_loading_bouncing_dots(message, duration).await,
            LoadingAnimation::Typing => async_loading_typing_effect(message, duration).await,
            LoadingAnimation::Pacman => async_loading_pacman(message, duration).await,
            LoadingAnimation::Snake => async_loading_snake(message, duration).await,
            LoadingAnimation::MovingDots => async_loading_moving_dots(message, duration).await,
            LoadingAnimation::Random => async_loading_dots(message, duration).await, // Fallback to dots
        }

        // Show cursor after animation completes
        let _ = Cursor::show_to_io();
    }
}

impl Default for AsyncLoadingAnimator {
    fn default() -> Self {
        Self::new(LoadingAnimation::MovingDots)
    }
}

impl From<LoadingAnimation> for AsyncLoadingAnimator {
    fn from(animation: LoadingAnimation) -> Self {
        Self::new(animation)
    }
}

// ============================================================================
// Sync loading animations (blocking, use std::thread::sleep)
// ============================================================================

/// Simple dots loading animation
pub fn loading_dots<W: Write>(writer: &mut W, message: &str, duration: u64, show_completion: bool) {
    write!(writer, "{}", message).unwrap();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        write!(writer, ".").unwrap();
        writer.flush().unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    if show_completion {
        writeln!(writer, " Done!").unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

/// Moon phase loading animation
pub fn loading_moon<W: Write>(writer: &mut W, message: &str, duration: u64, show_completion: bool) {
    let phases = ["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"];
    let start = Instant::now();
    let mut i = 0;
    while start.elapsed() < Duration::from_secs(duration) {
        write!(writer, "\r{} {}", message, phases[i % phases.len()]).unwrap();
        writer.flush().unwrap();
        i += 1;
        std::thread::sleep(Duration::from_millis(200));
    }
    if show_completion {
        writeln!(writer, "\rDone!{}", " ".repeat(message.len() + 2)).unwrap();
    } else {
        writeln!(writer, "\r{}", " ".repeat(message.len() + 2)).unwrap();
    }
}

/// Progress bar loading animation
pub fn loading_progress_bar<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let total = 100;
    let sleep_duration = Duration::from_millis(duration * 10);
    for i in 0..=total {
        let bar = "█".repeat(i) + &" ".repeat(total - i);
        write!(writer, "\r[{}] {}%", bar, i).unwrap();
        writer.flush().unwrap();
        std::thread::sleep(sleep_duration);
    }
    if show_completion {
        writeln!(
            writer,
            "\rCompleted!{}",
            " ".repeat(message.len() + total + 10)
        )
        .unwrap();
    } else {
        writeln!(writer, "\r{}", " ".repeat(message.len() + total + 10)).unwrap();
    }
}

/// Rainbow progress bar loading animation
pub fn loading_rainbow_bar<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let total: usize = 100;
    let sleep_duration = Duration::from_millis(duration * 10);
    for i in 0..=total {
        let color: Box<dyn Display> = match i % 6 {
            0 => Box::new(color::Fg(color::Red)),
            1 => Box::new(color::Fg(color::LightRed)),
            2 => Box::new(color::Fg(color::Yellow)),
            3 => Box::new(color::Fg(color::Green)),
            4 => Box::new(color::Fg(color::Blue)),
            5 => Box::new(color::Fg(color::Magenta)),
            _ => unreachable!(),
        };
        let bar = "█".repeat(i) + &" ".repeat(total - i);
        write!(
            writer,
            "\r{}{} [{}] {}%{}",
            cursor::Left(1000),
            color,
            bar,
            i,
            color::Fg(color::Reset)
        )
        .unwrap();
        writer.flush().unwrap();
        std::thread::sleep(sleep_duration);
    }
    if show_completion {
        writeln!(
            writer,
            "\rCompleted!{}",
            " ".repeat(message.len() + total + 10)
        )
        .unwrap();
    } else {
        writeln!(writer, "\r{}", " ".repeat(message.len() + total + 10)).unwrap();
    }
}

/// Bouncing dots loading animation
pub fn loading_bouncing_dots<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let ticks = ["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"];
    let start = Instant::now();
    let mut i = 0;
    while start.elapsed() < Duration::from_secs(duration) {
        write!(writer, "\r{} {}", ticks[i % ticks.len()], message).unwrap();
        writer.flush().unwrap();
        i += 1;
        std::thread::sleep(Duration::from_millis(150));
    }
    if show_completion {
        writeln!(writer, "\rDone!").unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

/// Typing effect loading animation
pub fn loading_typing_effect<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let mut typed = String::new();
    for c in message.chars() {
        typed.push(c);
        write!(writer, "\r{}", typed).unwrap();
        writer.flush().unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    std::thread::sleep(Duration::from_secs(duration));
    if show_completion {
        writeln!(writer, "\rDone!").unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

/// Pacman loading animation
pub fn loading_pacman<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let field_width = 30;
    let pacman_length = 5;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        let pos = (start.elapsed().as_millis() / 150 % field_width as u128) as usize;
        let mut field = vec!['.'; field_width];
        let start_idx = pos.saturating_sub(pacman_length - 1);
        for (i, cell) in field.iter_mut().enumerate().take(pos + 1).skip(start_idx) {
            if i == pos {
                *cell = if pos % 2 == 0 { 'C' } else { 'c' };
            } else {
                *cell = ' ';
            }
        }
        write!(writer, "\r{} {}", message, field.iter().collect::<String>()).unwrap();
        writer.flush().unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    if show_completion {
        writeln!(writer, "\rDone!").unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

/// Snake loading animation
pub fn loading_snake<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    let field_width = 30;
    let snake_length = 5;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        let pos = (start.elapsed().as_millis() / 150 % field_width as u128) as usize;
        let mut field = vec![' '; field_width];
        let start_idx = if pos >= snake_length - 1 {
            pos.saturating_sub(snake_length - 1)
        } else {
            0
        };
        for (i, cell) in field.iter_mut().enumerate().take(pos + 1).skip(start_idx) {
            *cell = if i == pos { '■' } else { '□' };
        }
        write!(writer, "\r{} {}", message, field.iter().collect::<String>()).unwrap();
        writer.flush().unwrap();
        std::thread::sleep(Duration::from_millis(100));
    }
    if show_completion {
        writeln!(writer, "\rDone!").unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

/// Moving dots loading animation
pub fn loading_moving_dots<W: Write>(
    writer: &mut W,
    message: &str,
    duration: u64,
    show_completion: bool,
) {
    // Braille pattern characters for smooth animation
    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

    let start = Instant::now();
    let mut frame_index = 0;

    while start.elapsed() < Duration::from_secs(duration) {
        write!(writer, "\r{} {}", message, frames[frame_index]).unwrap();
        writer.flush().unwrap();

        frame_index = (frame_index + 1) % frames.len();
        std::thread::sleep(Duration::from_millis(100));
    }

    if show_completion {
        writeln!(writer, "\r{} {}", message, frames[0]).unwrap();
    } else {
        writeln!(writer).unwrap();
    }
}

// ============================================================================
// Async loading animations (non-blocking, use tokio::time::sleep)
// ============================================================================

/// Async simple dots loading animation
pub async fn async_loading_dots(message: &str, duration: u64) {
    print!("{}", message);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        print!(".");
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!(" Done!");
}

/// Async moon phase loading animation
pub async fn async_loading_moon(message: &str, duration: u64) {
    let phases = ["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"];
    let start = Instant::now();
    let mut i = 0;
    while start.elapsed() < Duration::from_secs(duration) {
        print!("\r{} {}", message, phases[i % phases.len()]);
        std::io::stdout().flush().unwrap();
        i += 1;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    println!("\rDone!{}", " ".repeat(message.len() + 2));
}

/// Async progress bar loading animation
pub async fn async_loading_progress_bar(message: &str, duration: u64) {
    let total = 100;
    let sleep_duration = Duration::from_millis(duration * 10);
    for i in 0..=total {
        let bar = "█".repeat(i) + &" ".repeat(total - i);
        print!("\r[{}] {}%", bar, i);
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(sleep_duration).await;
    }
    println!("\rCompleted!{}", " ".repeat(message.len() + total + 10));
}

/// Async rainbow progress bar loading animation
pub async fn async_loading_rainbow_bar(message: &str, duration: u64) {
    let total: usize = 100;
    let sleep_duration = Duration::from_millis(duration * 10);
    for i in 0..=total {
        let bar = "█".repeat(i) + &" ".repeat(total - i);
        print!("\r{} [{}] {}%", cursor::Left(1000), bar, i);
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(sleep_duration).await;
    }
    println!("\rCompleted!{}", " ".repeat(message.len() + total + 10));
}

/// Async bouncing dots loading animation
pub async fn async_loading_bouncing_dots(message: &str, duration: u64) {
    let ticks = ["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"];
    let start = Instant::now();
    let mut i = 0;
    while start.elapsed() < Duration::from_secs(duration) {
        print!("\r{} {}", ticks[i % ticks.len()], message);
        std::io::stdout().flush().unwrap();
        i += 1;
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    println!("\rDone!");
}

/// Async typing effect loading animation
pub async fn async_loading_typing_effect(message: &str, duration: u64) {
    let mut typed = String::new();
    for c in message.chars() {
        typed.push(c);
        print!("\r{}", typed);
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    tokio::time::sleep(Duration::from_secs(duration)).await;
    println!("\rDone!");
}

/// Async pacman loading animation
pub async fn async_loading_pacman(message: &str, duration: u64) {
    let field_width = 30;
    let pacman_length = 5;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        let pos = (start.elapsed().as_millis() / 150 % field_width as u128) as usize;
        let mut field = vec!['.'; field_width];
        let start_idx = pos.saturating_sub(pacman_length - 1);
        for (i, cell) in field.iter_mut().enumerate().take(pos + 1).skip(start_idx) {
            if i == pos {
                *cell = if pos % 2 == 0 { 'C' } else { 'c' };
            } else {
                *cell = ' ';
            }
        }
        print!("\r{} {}", message, field.iter().collect::<String>());
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("\rDone!");
}

/// Async snake loading animation
pub async fn async_loading_snake(message: &str, duration: u64) {
    let field_width = 30;
    let snake_length = 5;
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(duration) {
        let pos = (start.elapsed().as_millis() / 150 % field_width as u128) as usize;
        let mut field = vec![' '; field_width];
        let start_idx = pos.saturating_sub(snake_length - 1);
        for (i, cell) in field.iter_mut().enumerate().take(pos + 1).skip(start_idx) {
            *cell = if i == pos { '■' } else { '□' };
        }
        print!("\r{} {}", message, field.iter().collect::<String>());
        std::io::stdout().flush().unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("\rDone!");
}

/// Async moving dots loading animation
pub async fn async_loading_moving_dots(message: &str, duration: u64) {
    // Braille pattern characters for smooth animation
    let frames = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

    let start = Instant::now();
    let mut frame_index = 0;

    while start.elapsed() < Duration::from_secs(duration) {
        print!("\r{} {}", message, frames[frame_index]);
        std::io::stdout().flush().unwrap();

        frame_index = (frame_index + 1) % frames.len();
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    println!("\r{} {}", message, frames[0]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn test_loading_dots() {
        let mut output = Cursor::new(Vec::new());
        loading_dots(&mut output, "Test", 0, true);
        let result = String::from_utf8(output.into_inner()).unwrap();
        assert!(result.contains(" Done!"));
    }

    #[test]
    fn test_animation_from_str() {
        assert_eq!(
            "dots".parse::<LoadingAnimation>().ok(),
            Some(LoadingAnimation::Dots)
        );
        assert_eq!(
            "moon".parse::<LoadingAnimation>().ok(),
            Some(LoadingAnimation::Moon)
        );
        assert_eq!("invalid".parse::<LoadingAnimation>().ok(), None);
    }

    #[test]
    fn test_animation_as_str() {
        assert_eq!(LoadingAnimation::Dots.as_str(), "dots");
        assert_eq!(LoadingAnimation::Moon.as_str(), "moon");
        assert_eq!(LoadingAnimation::Random.as_str(), "random");
    }

    #[test]
    fn test_animator_default() {
        let animator = LoadingAnimator::default();
        assert_eq!(animator.animation, LoadingAnimation::MovingDots);
    }

    #[test]
    fn test_animator_random() {
        let animator = LoadingAnimator::random();
        // random() returns a specific animation, effectively resolving randomness at creation for this method?
        // No, L97: LoadingAnimator::random() -> Self { animation: LoadingAnimation::random() }
        // L46: LoadingAnimation::random() returns a specific variant (not Random variant).
        // So animator.animation will be one of the concrete types.
        // And definitely not Random variant (which is distinct).
        assert_ne!(animator.animation, LoadingAnimation::Random);
    }

    #[test]
    fn test_async_animator_default() {
        let animator = AsyncLoadingAnimator::default();
        assert_eq!(animator.animation, LoadingAnimation::MovingDots);
    }

    #[test]
    fn test_async_animator_from_animation() {
        let animator = AsyncLoadingAnimator::from(LoadingAnimation::Dots);
        assert_eq!(animator.animation, LoadingAnimation::Dots);
    }
}
