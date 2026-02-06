pub mod progress;

/// Verbosity levels
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Verbosity {
    Quiet,
    Normal,
    Verbose,
    Debug,
}

impl Default for Verbosity {
    fn default() -> Self {
        Self::Normal
    }
}

/// Helper to print based on verbosity
pub struct Console {
    verbosity: Verbosity,
}

impl Console {
    pub fn new(verbosity: Verbosity) -> Self {
        Self { verbosity }
    }

    pub fn log(&self, msg: &str) {
        if self.verbosity >= Verbosity::Normal {
            println!("{}", msg);
        }
    }

    pub fn verbose(&self, msg: &str) {
        if self.verbosity >= Verbosity::Verbose {
            println!("[VERBOSE] {}", msg);
        }
    }
    
    pub fn debug(&self, msg: &str) {
        if self.verbosity >= Verbosity::Debug {
             println!("[DEBUG] {}", msg);
        }
    }
}
