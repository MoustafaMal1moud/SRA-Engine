//! Enhanced CLI UI Module
//!
//! Provides modern, clean, and highly interactive terminal UI components
//! with smooth animations, loading indicators, and professional ASCII design.

use colored::Colorize;
use console::Term;
use indicatif::{ProgressBar, ProgressStyle};
use std::io::{self, Write};
use std::thread;
use std::time::Duration;

// ============================================================================
// Color Theme
// ============================================================================

#[allow(dead_code)]
pub struct ColorTheme {
    pub primary: &'static str,
    pub secondary: &'static str,
    pub success: &'static str,
    pub warning: &'static str,
    pub error: &'static str,
    pub info: &'static str,
    pub muted: &'static str,
}

impl ColorTheme {
    pub const fn default() -> Self {
        Self {
            primary: "bright cyan",
            secondary: "bright blue",
            success: "bright green",
            warning: "bright yellow",
            error: "bright red",
            info: "bright blue",
            muted: "bright black",
        }
    }
}

// ============================================================================
// Enhanced UI Structure
// ============================================================================

pub struct EnhancedUI {
    no_color: bool,
    quiet: bool,
    #[allow(dead_code)]
    theme: ColorTheme,
    terminal_width: usize,
}

impl EnhancedUI {
    /// Create a new enhanced UI instance
    pub fn new(no_color: bool, quiet: bool) -> Self {
        let terminal_width = term_size::dimensions()
            .map(|(w, _)| w)
            .unwrap_or(80)
            .min(120);

        Self {
            no_color,
            quiet,
            theme: ColorTheme::default(),
            terminal_width,
        }
    }

    // ========================================================================
    // Banner System
    // ========================================================================

    /// Display the main application banner with typing effect and gradient animation
    pub fn display_banner(&self, version: &str) {
        if self.quiet {
            return;
        }

        // Ensure a clean terminal before drawing the banner
        self.clear_screen();

        // Define the banner lines (ASCII art)
        // Define the banner lines (ASCII art) with a few decorative symbols
        let banner_lines = vec![
            "╔═══════════════════════════════════════════════════════════════════════════╗",
            "║                                                                           ║",
            "║    ███████╗██████╗  █████╗     ███████╗███╗   ██╗ ██████╗ ██╗███╗   ██╗   ║",
            "║    ██╔════╝██╔══██╗██╔══██╗    ██╔════╝████╗  ██║██╔════╝ ██║████╗  ██║   ║",
            "║    ███████╗██████╔╝███████║    █████╗  ██╔██╗ ██║██║  ███╗██║██╔██╗ ██║   ║",
            "║    ╚════██║██╔══██╗██╔══██║    ██╔══╝  ██║╚██╗██║██║   ██║██║██║╚██╗██║   ║",
            "║    ███████║██║  ██║██║  ██║    ███████╗██║ ╚████║╚██████╔╝██║██║ ╚████║   ║",
            "║    ╚══════╝╚═╝  ╚═╝╚═╝  ╚═╝    ╚══════╝╚═╝  ╚═══╝ ╚═════╝ ╚═╝╚═╝  ╚═══╝   ║",
            "║                                                                           ║",
            "║              Structured Randomness Algorithm - Napoleon Engine            ║",
            "║                    Intelligent Irrigation Management                      ║",
        ];

      // Premium true‑color palette for a richer visual experience
        use colored::Color;
        let premium_colors = [
            Color::TrueColor { r: 0, g: 255, b: 159 },   // spring green
            Color::TrueColor { r: 0, g: 255, b: 255 },   // cyan
            Color::TrueColor { r: 0, g: 230, b: 118 },   // emerald
            Color::TrueColor { r: 64, g: 224, b: 208 },  // turquoise
            Color::TrueColor { r: 0, g: 206, b: 209 },   // dark turquoise
            Color::TrueColor { r: 72, g: 209, b: 204 },  // medium turquoise
            Color::TrueColor { r: 0, g: 191, b: 255 },   // deep sky blue
            Color::TrueColor { r: 127, g: 255, b: 212 }, // aquamarine
        ];
        // Render banner with gradient colors and subtle typing jitter
        // Use premium true‑color palette for rendering
        let gradient = premium_colors; // alias for clarity
        for (i, line) in banner_lines.iter().enumerate() {
            let colored_line = if self.no_color {
                line.to_string()
            } else {
                line.color(gradient[i % gradient.len()]).to_string()
            };
            println!("{}", colored_line);
            // Slight jitter for organic feel
            let jitter = 20 + (i as u64 % 21);
            thread::sleep(Duration::from_millis(30 + jitter));
        }
        let version_line = format!(
            "║                            Version {}                                  ║",
            version
        );
        self.type_text(&version_line, 10);

        // Bottom border line
        let bottom_line = "╚═══════════════════════════════════════════════════════════════════════════╝";
        if self.no_color {
            println!("{}", bottom_line);
        } else {
            println!("{}", bottom_line.bright_cyan());
        }
        println!();
    }

    /// Display a minimal banner for quick operations
    #[allow(dead_code)]
    pub fn display_minimal_banner(&self, title: &str) {
        if self.quiet {
            return;
        }

        let line = "═".repeat(self.terminal_width);
        if self.no_color {
            println!("\n{}\n  {}\n{}\n", line, title, line);
        } else {
            println!(
                "\n{}\n  {}\n{}\n",
                line.bright_cyan(),
                title.bright_white().bold(),
                line.bright_cyan()
            );
        }
    }

    // ========================================================================
    // Animation Effects
    // ========================================================================

    /// Type out text with a typing effect
    pub fn type_text(&self, text: &str, delay_ms: u64) {
        if self.quiet {
            println!("{}", text);
            return;
        }

        let stdout = io::stdout();
        let mut handle = stdout.lock();

        for ch in text.chars() {
            if self.no_color {
                print!("{}", ch);
            } else {
                print!("{}", ch.to_string().bright_cyan());
            }
            let _ = handle.flush();
            thread::sleep(Duration::from_millis(delay_ms));
        }
        println!();
    }

    /// Display text with fade-in effect (progressive reveal)
    pub fn fade_in_text(&self, text: &str) {
        if self.quiet {
            println!("{}", text);
            return;
        }

        let words: Vec<&str> = text.split_whitespace().collect();
        for (i, word) in words.iter().enumerate() {
            if i > 0 {
                print!(" ");
            }
            if self.no_color {
                print!("{}", word);
            } else {
                print!("{}", word.bright_white());
            }
            io::stdout().flush().unwrap();
            thread::sleep(Duration::from_millis(50));
        }
        println!();
    }

    /// Progressive line reveal with animation
    pub fn reveal_lines(&self, lines: &[&str], delay_ms: u64) {
        if self.quiet {
            for line in lines {
                println!("{}", line);
            }
            return;
        }

        for line in lines {
            if self.no_color {
                println!("{}", line);
            } else {
                println!("{}", line.bright_white());
            }
            thread::sleep(Duration::from_millis(delay_ms));
        }
    }

    // ========================================================================
    // Loading Indicators
    // ========================================================================

    /// Create an enhanced progress bar
    pub fn create_progress_bar(&self, total: u64, message: &str) -> ProgressBar {
        let pb = ProgressBar::new(total);

        if self.no_color {
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("{msg}\n[{bar:40}] {pos}/{len} ({percent}%) | ETA: {eta}")
                    .unwrap()
                    .progress_chars("=>-"),
            );
        } else {
            pb.set_style(
                ProgressStyle::default_bar()
                    .template("{msg}\n{spinner:.cyan} [{bar:40.cyan/blue}] {pos}/{len} ({percent}%) | ETA: {eta}")
                    .unwrap()
                    .progress_chars("=>-"),
            );
        }

        pb.set_message(message.to_string());
        pb
    }

    /// Create an enhanced spinner
    pub fn create_spinner(&self, message: &str) -> ProgressBar {
        let spinner = ProgressBar::new_spinner();

        if self.no_color {
            spinner.set_style(
                ProgressStyle::default_spinner()
                    .template("{spinner} {msg}")
                    .unwrap()
                    .tick_strings(&["-", "\\", "|", "/", "-", "\\", "|", "/"]),
            );
        } else {
            spinner.set_style(
                ProgressStyle::default_spinner()
                    .template("{spinner:.cyan} {msg}")
                    .unwrap()
                    .tick_strings(&["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"]),
            );
        }

        spinner.set_message(message.to_string());
        spinner.enable_steady_tick(Duration::from_millis(80));
        spinner
    }

    /// Create a task progress indicator
    pub fn create_task_progress(&self, total_tasks: usize) -> TaskProgress {
        TaskProgress::new(total_tasks, self.no_color)
    }

    // ========================================================================
    // Section Management
    // ========================================================================

    /// Display a major section header
    pub fn section_header(&self, title: &str) {
        if self.quiet {
            return;
        }

        let line = "═".repeat(self.terminal_width);

        if self.no_color {
            println!("\n{}", line);
            println!("{}", title.to_uppercase());
            println!("{}\n", line);
        } else {
            println!("\n{}", line.bright_cyan());
            println!("{}", title.to_uppercase().bright_white().bold());
            println!("{}\n", line.bright_cyan());
        }
    }

    /// Display a subsection header
    #[allow(dead_code)]
    pub fn subsection_header(&self, title: &str) {
        if self.quiet {
            return;
        }

        let line = "─".repeat(self.terminal_width);

        if self.no_color {
            println!("\n{}", title);
            println!("{}", line);
        } else {
            println!("\n{}", title.bright_blue().bold());
            println!("{}", line.bright_black());
        }
    }

    /// Display a horizontal separator
    pub fn separator(&self) {
        if self.quiet {
            return;
        }

        let line = "─".repeat(self.terminal_width);
        if self.no_color {
            println!("{}", line);
        } else {
            println!("{}", line.bright_black());
        }
    }

    /// Display a heavy separator
    #[allow(dead_code)]
    pub fn heavy_separator(&self) {
        if self.quiet {
            return;
        }

        let line = "━".repeat(self.terminal_width);
        if self.no_color {
            println!("{}", line);
        } else {
            println!("{}", line.bright_cyan());
        }
    }

    // ========================================================================
    // Message Display
    // ========================================================================

    /// Display a success message
    pub fn success(&self, message: &str) {
        if self.quiet {
            return;
        }

        if self.no_color {
            println!("[SUCCESS] {}", message);
        } else {
            println!(
                "{} {}",
                "[SUCCESS]".bright_green().bold(),
                message.bright_white()
            );
        }
    }

    /// Display an info message
    pub fn info(&self, message: &str) {
        if self.quiet {
            return;
        }

        if self.no_color {
            println!("[INFO] {}", message);
        } else {
            println!(
                "{} {}",
                "[INFO]".bright_blue().bold(),
                message.bright_white()
            );
        }
    }

    /// Display a warning message
    pub fn warning(&self, message: &str) {
        if self.no_color {
            eprintln!("[WARNING] {}", message);
        } else {
            eprintln!(
                "{} {}",
                "[WARNING]".bright_yellow().bold(),
                message.bright_white()
            );
        }
    }

    /// Display an error message
    pub fn error(&self, message: &str) {
        if self.no_color {
            eprintln!("[ERROR] {}", message);
        } else {
            eprintln!(
                "{} {}",
                "[ERROR]".bright_red().bold(),
                message.bright_white()
            );
        }
    }

    /// Display a debug message (only if verbose)
    #[allow(dead_code)]
    pub fn debug(&self, message: &str) {
        if self.quiet {
            return;
        }

        if self.no_color {
            println!("[DEBUG] {}", message);
        } else {
            println!(
                "{} {}",
                "[DEBUG]".bright_black().bold(),
                message.bright_black()
            );
        }
    }

    // ========================================================================
    // Structured Data Display
    // ========================================================================

    /// Display a key-value pair
    pub fn key_value(&self, key: &str, value: &str) {
        if self.quiet {
            return;
        }

        let indent = "  ";
        if self.no_color {
            println!("{}{}: {}", indent, key, value);
        } else {
            println!("{}{}: {}", indent, key.bright_blue(), value.bright_white());
        }
    }

    /// Display a bullet point
    pub fn bullet(&self, text: &str) {
        if self.quiet {
            return;
        }

        if self.no_color {
            println!("  * {}", text);
        } else {
            println!("  {} {}", "*".bright_cyan(), text.bright_white());
        }
    }

    /// Display a numbered item
    #[allow(dead_code)]
    pub fn numbered_item(&self, number: usize, text: &str) {
        if self.quiet {
            return;
        }

        if self.no_color {
            println!("  {}. {}", number, text);
        } else {
            println!(
                "  {}. {}",
                number.to_string().bright_cyan(),
                text.bright_white()
            );
        }
    }

    /// Display a tree item
    pub fn tree_item(&self, level: usize, text: &str, is_last: bool) {
        if self.quiet {
            return;
        }

        let prefix = if level == 0 {
            if is_last {
                "└─"
            } else {
                "├─"
            }
        } else if is_last {
            "  └─"
        } else {
            "  ├─"
        };

        if self.no_color {
            println!("{}{} {}", "  ".repeat(level), prefix, text);
        } else {
            println!(
                "{}{} {}",
                "  ".repeat(level),
                prefix.bright_black(),
                text.bright_white()
            );
        }
    }

    // ========================================================================
    // Interactive Elements
    // ========================================================================

    /// Display a confirmation prompt
    #[allow(dead_code)]
    pub fn confirm(&self, message: &str, default: bool) -> bool {
        if self.quiet {
            return default;
        }

        let prompt = if default {
            format!("{} [Y/n]: ", message)
        } else {
            format!("{} [y/N]: ", message)
        };

        if self.no_color {
            print!("{}", prompt);
        } else {
            print!("{} ", message.bright_yellow());
            print!(
                "{}",
                if default { "[Y/n]:" } else { "[y/N]:" }.bright_black()
            );
        }

        io::stdout().flush().unwrap();

        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim().to_lowercase();

        if input.is_empty() {
            default
        } else {
            input.starts_with('y')
        }
    }

    /// Display an input prompt
    #[allow(dead_code)]
    pub fn prompt(&self, message: &str, default: Option<&str>) -> String {
        if let Some(def) = default {
            if self.no_color {
                print!("{} [{}]: ", message, def);
            } else {
                print!(
                    "{} {}: ",
                    message.bright_cyan(),
                    format!("[{}]", def).bright_black()
                );
            }
        } else if self.no_color {
            print!("{}: ", message);
        } else {
            print!("{}: ", message.bright_cyan());
        }

        io::stdout().flush().unwrap();

        let mut input = String::new();
        io::stdin().read_line(&mut input).unwrap();
        let input = input.trim().to_string();

        if input.is_empty() {
            default.unwrap_or("").to_string()
        } else {
            input
        }
    }

    /// Display a selection menu
    #[allow(dead_code)]
    pub fn select(&self, message: &str, options: &[&str]) -> usize {
        if self.quiet {
            return 0;
        }

        if self.no_color {
            println!("\n{}", message);
        } else {
            println!("\n{}", message.bright_cyan().bold());
        }

        for (i, option) in options.iter().enumerate() {
            if self.no_color {
                println!("  {}. {}", i + 1, option);
            } else {
                println!(
                    "  {}. {}",
                    (i + 1).to_string().bright_blue(),
                    option.bright_white()
                );
            }
        }

        loop {
            if self.no_color {
                print!("\nSelect [1-{}]: ", options.len());
            } else {
                print!("\n{} ", "Select".bright_yellow());
                print!("{}: ", format!("[1-{}]", options.len()).bright_black());
            }

            io::stdout().flush().unwrap();

            let mut input = String::new();
            io::stdin().read_line(&mut input).unwrap();

            if let Ok(choice) = input.trim().parse::<usize>() {
                if choice > 0 && choice <= options.len() {
                    return choice - 1;
                }
            }

            self.error("Invalid selection. Please try again.");
        }
    }

    // ========================================================================
    // Table Display
    // ========================================================================

    /// Display a simple table
    #[allow(dead_code)]
    pub fn table(&self, headers: &[&str], rows: &[Vec<String>]) {
        if self.quiet {
            return;
        }

        // Calculate column widths
        let mut widths = headers.iter().map(|h| h.len()).collect::<Vec<_>>();
        for row in rows {
            for (i, cell) in row.iter().enumerate() {
                if i < widths.len() {
                    widths[i] = widths[i].max(cell.len());
                }
            }
        }

        // Print header
        print!("  ");
        for (i, header) in headers.iter().enumerate() {
            if self.no_color {
                print!("{:<width$}  ", header, width = widths[i]);
            } else {
                print!(
                    "{:<width$}  ",
                    header.bright_blue().bold(),
                    width = widths[i]
                );
            }
        }
        println!();

        // Print separator
        print!("  ");
        for width in &widths {
            print!("{}  ", "─".repeat(*width));
        }
        println!();

        // Print rows
        for row in rows {
            print!("  ");
            for (i, cell) in row.iter().enumerate() {
                if i < widths.len() {
                    if self.no_color {
                        print!("{:<width$}  ", cell, width = widths[i]);
                    } else {
                        print!("{:<width$}  ", cell.bright_white(), width = widths[i]);
                    }
                }
            }
            println!();
        }
    }

    // ========================================================================
    // Utility Functions
    // ========================================================================

    /// Clear the terminal screen
    pub fn clear_screen(&self) {
        if !self.quiet {
            // Use console crate for cross-platform clearing
            let term = Term::stdout();
            let _ = term.clear_screen();
            
            // Force ANSI clear for modern terminals (VS Code, Windows Terminal)
            // \x1B[2J = Clear entire screen
            // \x1B[3J = Clear scrollback buffer
            // \x1B[H  = Move cursor to home position
            print!("\x1B[2J\x1B[3J\x1B[H");
            let _ = io::stdout().flush();
        }
    }

    /// Print a blank line
    pub fn blank_line(&self) {
        if !self.quiet {
            println!();
        }
    }

    /// Get terminal width
    #[allow(dead_code)]
    pub fn terminal_width(&self) -> usize {
        self.terminal_width
    }

    /// Get no_color setting
    pub fn no_color(&self) -> bool {
        self.no_color
    }
}

// ============================================================================
// Task Progress Tracker
// ============================================================================

pub struct TaskProgress {
    total: usize,
    completed: usize,
    no_color: bool,
}

impl TaskProgress {
    pub fn new(total: usize, no_color: bool) -> Self {
        Self {
            total,
            completed: 0,
            no_color,
        }
    }

    pub fn start_task(&self, task_name: &str) {
        if self.no_color {
            println!(
                "  [{}/{}] Starting: {}",
                self.completed + 1,
                self.total,
                task_name
            );
        } else {
            println!(
                "  {} {} {}",
                format!("[{}/{}]", self.completed + 1, self.total).bright_blue(),
                "Starting:".bright_black(),
                task_name.bright_white()
            );
        }
    }

    pub fn complete_task(&mut self, task_name: &str) {
        self.completed += 1;
        if self.no_color {
            println!(
                "  [{}/{}] Completed: {}",
                self.completed, self.total, task_name
            );
        } else {
            println!(
                "  {} {} {}",
                format!("[{}/{}]", self.completed, self.total).bright_green(),
                "Completed:".bright_black(),
                task_name.bright_white()
            );
        }
    }

    #[allow(dead_code)]
    pub fn fail_task(&self, task_name: &str, error: &str) {
        if self.no_color {
            eprintln!(
                "  [{}/{}] Failed: {} - {}",
                self.completed + 1,
                self.total,
                task_name,
                error
            );
        } else {
            eprintln!(
                "  {} {} {} - {}",
                format!("[{}/{}]", self.completed + 1, self.total).bright_red(),
                "Failed:".bright_red().bold(),
                task_name.bright_white(),
                error.bright_red()
            );
        }
    }

    #[allow(dead_code)]
    pub fn is_complete(&self) -> bool {
        self.completed >= self.total
    }

    #[allow(dead_code)]
    pub fn progress_percentage(&self) -> f32 {
        if self.total == 0 {
            100.0
        } else {
            (self.completed as f32 / self.total as f32) * 100.0
        }
    }
}

// ============================================================================
// Box Drawing Helpers
// ============================================================================

pub struct BoxDrawer {
    no_color: bool,
}

impl BoxDrawer {
    pub fn new(no_color: bool) -> Self {
        Self { no_color }
    }

    pub fn draw_box(&self, title: &str, content: &[&str], width: usize) {
        let top = format!("╭{}╮", "─".repeat(width - 2));
        let bottom = format!("╰{}╯", "─".repeat(width - 2));
        let title_line = format!("│ {} {}│", title, " ".repeat(width - title.len() - 4));
        let separator = format!("├{}┤", "─".repeat(width - 2));

        if self.no_color {
            println!("{}", top);
            println!("{}", title_line);
            println!("{}", separator);
            for line in content {
                println!("│ {}{} │", line, " ".repeat(width - line.len() - 4));
            }
            println!("{}", bottom);
        } else {
            println!("{}", top.bright_cyan());
            println!(
                "│ {} {}│",
                title.bright_white().bold(),
                " ".repeat(width - title.len() - 4)
            );
            println!("{}", separator.bright_cyan());
            for line in content {
                println!("│ {}{} │", line, " ".repeat(width - line.len() - 4));
            }
            println!("{}", bottom.bright_cyan());
        }
    }
}

// ============================================================================
// Animation Presets
// ============================================================================

pub struct AnimationPresets;

impl AnimationPresets {
    /// Simulate a boot sequence animation
    pub fn boot_sequence(ui: &EnhancedUI, steps: &[&str]) {
        for step in steps {
            let spinner = ui.create_spinner(step);
            thread::sleep(Duration::from_millis(500));
            spinner.finish_with_message(format!("{} - Done", step));
        }
    }

    /// Show a countdown
    #[allow(dead_code)]
    pub fn countdown(ui: &EnhancedUI, seconds: u64) {
        for i in (1..=seconds).rev() {
            if ui.no_color {
                print!("\rStarting in {}... ", i);
            } else {
                print!(
                    "\r{} {}... ",
                    "Starting in".bright_yellow(),
                    i.to_string().bright_white().bold()
                );
            }
            io::stdout().flush().unwrap();
            thread::sleep(Duration::from_secs(1));
        }
        println!();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ui_creation() {
        let ui = EnhancedUI::new(false, false);
        assert!(!ui.no_color);
        assert!(!ui.quiet);
    }

    #[test]
    fn test_task_progress() {
        let mut progress = TaskProgress::new(3, true);
        assert_eq!(progress.progress_percentage(), 0.0);

        progress.complete_task("Task 1");
        assert_eq!(progress.progress_percentage(), 33.333336);

        progress.complete_task("Task 2");
        progress.complete_task("Task 3");
        assert!(progress.is_complete());
    }
}
