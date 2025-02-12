use clap::Parser;
use indicatif::{ProgressBar, ProgressStyle};
use std::{thread, time::Duration};

/// CLI tool with multiple loading animations.
/// This version uses owned data (via to_owned()) to avoid leaking.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    /// Sets a custom name
    #[arg(short, long)]
    name: Option<String>,

    /// Enables verbose mode
    #[arg(short, long)]
    verbose: bool,

    /// Choose animation style:
    /// "dots", "moon", "bar", "rainbow", "bouncing", "typing",
    /// "pacman", "snake", "moving_dots"
    #[arg(short, long, default_value = "dots")]
    animation: String,

    /// Choose process type: "fetch", "install", "compute"
    #[arg(short, long, default_value = "fetch")]
    process: String,
}

fn main() {
    let args = Args::parse();

    // Dispatch to the selected process simulation.
    match args.process.as_str() {
        "fetch" => simulate_fetch_process(&args.animation),
        "install" => simulate_install_process(&args.animation),
        "compute" => simulate_computation_process(&args.animation),
        _ => {
            eprintln!("Invalid process type! Using default: fetch.");
            simulate_fetch_process(&args.animation);
        }
    }

    if let Some(name) = args.name {
        println!("Hello, {}!", name);
    } else {
        println!("Hello, world!");
    }
    if args.verbose {
        println!("Verbose mode enabled.");
    }
}

fn simulate_fetch_process(animation: &str) {
    show_loading("Fetching data...", animation, 3);
    println!("✅ Data successfully retrieved!");
}

fn simulate_install_process(animation: &str) {
    show_loading("Downloading package...", animation, 2);
    show_loading("Installing...", animation, 3);
    show_loading("Finalizing setup...", animation, 2);
    println!("✅ Installation complete!");
}

fn simulate_computation_process(animation: &str) {
    show_loading("Performing calculations...", animation, 4);
    show_loading("Optimizing results...", animation, 3);
    println!("✅ Computation finished!");
}

/// Dispatches to the correct animation function.
fn show_loading(message: &str, animation: &str, duration: u64) {
    match animation {
        "dots" => loading_dots(message, duration),
        "moon" => loading_moon(message, duration),
        "bar" => loading_progress_bar(message, duration),
        "rainbow" => loading_rainbow_bar(message, duration),
        "bouncing" => loading_bouncing_dots(message, duration),
        "typing" => loading_typing_effect(message, duration),
        "pacman" => loading_pacman(message, duration),
        "snake" => loading_snake(message, duration),
        "moving_dots" => loading_moving_dots(message, duration),
        _ => {
            eprintln!("Invalid animation type! Using default: dots.");
            loading_dots(message, duration);
        }
    }
}

/// Simple spinner (dots) animation.
fn loading_dots(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .template("{spinner} {msg}")
            .unwrap(),
    );
    spinner.set_message(message.to_owned());
    spinner.enable_steady_tick(Duration::from_millis(100));
    thread::sleep(Duration::from_secs(duration));
    spinner.finish_with_message("Done!");
}

/// Moon phase spinner animation.
fn loading_moon(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .tick_strings(&["🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"])
            .template("{spinner} {msg}")
            .unwrap(),
    );
    spinner.set_message(message.to_owned());
    spinner.enable_steady_tick(Duration::from_millis(200));
    thread::sleep(Duration::from_secs(duration));
    spinner.finish_with_message("Done!");
}

/// Standard progress bar animation.
fn loading_progress_bar(message: &str, duration: u64) {
    let bar = ProgressBar::new(100);
    bar.set_style(
        ProgressStyle::default_bar()
            .template("[{wide_bar}] {percent}% {msg}")
            .unwrap(),
    );
    bar.set_message(message.to_owned());
    for i in 0..=100 {
        bar.set_position(i);
        thread::sleep(Duration::from_millis((duration * 10) as u64));
    }
    bar.finish_with_message("Completed!");
}

/// Rainbow progress bar animation with a dynamic template.
fn loading_rainbow_bar(message: &str, duration: u64) {
    let bar = ProgressBar::new(100);
    let colors = ["🔴", "🟠", "🟡", "🟢", "🔵", "🟣"];
    bar.set_message(message.to_owned());
    for i in 0..=100 {
        let color = colors[i as usize % colors.len()];
        // Use doubled braces to escape literal placeholders.
        let dynamic_template = format!("{} [{{wide_bar}}] {}% {{msg}}", color, i);
        bar.set_style(
            ProgressStyle::default_bar()
                .template(&dynamic_template)
                .unwrap(),
        );
        bar.set_position(i);
        thread::sleep(Duration::from_millis((duration * 10) as u64));
    }
    bar.finish_with_message("Completed!");
}

/// Bouncing dots spinner animation.
fn loading_bouncing_dots(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .tick_strings(&["⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"])
            .template("{spinner} {msg}")
            .unwrap(),
    );
    spinner.set_message(message.to_owned());
    spinner.enable_steady_tick(Duration::from_millis(150));
    thread::sleep(Duration::from_secs(duration));
    spinner.finish_with_message("Done!");
}

/// Typing effect spinner animation.
fn loading_typing_effect(message: &str, duration: u64) {
    let text = message.to_owned();
    let spinner = ProgressBar::new_spinner();
    spinner.set_style(
        ProgressStyle::default_spinner()
            .template("{msg}")
            .unwrap(),
    );
    let mut typed = String::new();
    for c in text.chars() {
        typed.push(c);
        spinner.set_message(typed.clone());
        thread::sleep(Duration::from_millis(100));
    }
    thread::sleep(Duration::from_secs(duration));
    spinner.finish_with_message("Done!");
}

/// Pac-Man spinner animation.
fn loading_pacman(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    // Two frames that alternate to simulate Pac-Man's mouth opening and closing.
    let tick_strings = ["ᗧ", "ᗣ"];
    spinner.set_style(
        ProgressStyle::default_spinner()
            .tick_strings(&tick_strings)
            .template("{spinner} {msg}")
            .unwrap(),
    );
    spinner.set_message(message.to_owned());
    spinner.enable_steady_tick(Duration::from_millis(300));
    thread::sleep(Duration::from_secs(duration));
    spinner.finish_with_message("Done!");
}

/// Snake game simulation animation.
/// A snake of fixed length moves horizontally across a field.
fn loading_snake(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    spinner.enable_steady_tick(Duration::from_millis(100));
    let field_width = 30;      // Width of the playing field.
    let snake_length = 5;      // Length of the snake.
    let start_time = std::time::Instant::now();
    while start_time.elapsed().as_secs() < duration {
        // Advance position based on elapsed time.
        let pos = (start_time.elapsed().as_millis() / 150) as usize % field_width;
        let mut field = vec![' '; field_width];
        // Determine starting index of the snake (ensure no underflow).
        let start_index = if pos >= snake_length - 1 {
            pos - snake_length + 1
        } else {
            0
        };
        // Fill in the snake body.
        for i in start_index..=pos {
            if i < field_width {
                if i == pos {
                    field[i] = '🐍'; // Snake head.
                } else {
                    field[i] = '■';  // Snake body.
                }
            }
        }
        let field_str: String = field.into_iter().collect();
        spinner.set_message(format!("{} {}", message.to_owned(), field_str));
        thread::sleep(Duration::from_millis(100));
    }
    spinner.finish_with_message("Done!");
}

/// Moving dots animation.
/// A few dots move (from left to right) across a fixed-width field (simulating a progress bar).
fn loading_moving_dots(message: &str, duration: u64) {
    let spinner = ProgressBar::new_spinner();
    spinner.enable_steady_tick(Duration::from_millis(100));
    let field_width = 50; // Simulated terminal width.
    let start_time = std::time::Instant::now();
    while start_time.elapsed().as_secs() < duration {
        // Calculate linear progress: 0.0 to 1.0
        let progress = start_time.elapsed().as_secs_f64() / duration as f64;
        let pos = (progress * field_width as f64) as usize;
        let mut field = vec![' '; field_width];
        // Place one or two dots at (or near) the current position.
        if pos < field_width {
            field[pos] = '.';
        }
        if pos + 1 < field_width {
            field[pos + 1] = '.';
        }
        let field_str: String = field.into_iter().collect();
        spinner.set_message(format!("{} {}", message.to_owned(), field_str));
        thread::sleep(Duration::from_millis(100));
    }
    spinner.finish_with_message("Done!");
}
