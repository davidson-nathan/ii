# Professional Progress Reporting Plan

## Overview
This plan outlines the implementation of professional progress reporting for the package manager, similar to pacman's detailed output format. The goal is to provide clear, informative feedback during package operations including downloads, installations, and updates.

## Current State Analysis

### Existing Components
1. **[`src/infra/progress.rs`](src/infra/progress.rs)** - Basic loading animations (dots, moon, bar, rainbow, etc.)
2. **[`src/infra/download.rs`](src/infra/download.rs)** - Single-file download with basic `indicatif` progress bar
3. **[`src/backends/native/mod.rs`](src/backends/native/mod.rs)** - Simple loading animations for operations
4. **[`src/app/workflow.rs`](src/app/workflow.rs)** - Basic install workflow with minimal progress feedback

### Limitations
- No multi-progress bar support for concurrent downloads
- No download speed calculation or ETA display
- No package resolution progress
- No integrity checking progress
- No detailed transaction progress
- Terminal output not optimized for professional appearance

## Architecture Design

### Component Structure

```
src/infra/
├── progress/
│   ├── mod.rs              # Progress module entry point
│   ├── multi_bar.rs        # Multi-progress bar manager
│   ├── download_bar.rs     # Individual download progress bar
│   ├── stage_tracker.rs    # Operation stage tracking
│   └── formatter.rs        # Terminal output formatter
├── download.rs             # Enhanced download with progress
└── rate_limit.rs           # Existing rate limiter

src/app/
├── workflow.rs             # Enhanced with progress
├── cross_install.rs        # Enhanced with progress
└── updater.rs              # Enhanced with progress

src/cli/
├── render/
│   ├── mod.rs              # Console output (existing)
│   └── progress_theme.rs   # Progress bar themes
└── commands/
    └── *.rs                # Command handlers with progress
```

## Detailed Implementation Plan

### Phase 1: Core Progress Infrastructure

#### 1.1 Multi-Progress Bar Manager (`src/infra/progress/multi_bar.rs`)
**Purpose**: Manage multiple concurrent progress bars with proper terminal layout

**Key Features**:
- Vertical stacking of progress bars
- Dynamic addition/removal of bars
- Terminal size awareness and wrapping
- Support for both download and operation bars

**Interface**:
```rust
pub struct MultiProgressManager {
    bars: Vec<ProgressBar>,
    terminal_width: usize,
}

impl MultiProgressManager {
    pub fn new() -> Self;
    pub fn add_download_bar(&mut self, name: &str, total: u64) -> ProgressBar;
    pub fn add_operation_bar(&mut self, message: &str) -> ProgressBar;
    pub fn remove_bar(&mut self, bar: ProgressBar);
    pub fn finish_all(&self);
}
```

#### 1.2 Download Progress Bar (`src/infra/progress/download_bar.rs`)
**Purpose**: Enhanced download progress with speed and ETA calculation

**Key Features**:
- Real-time speed calculation (bytes/sec)
- ETA estimation based on current speed
- Smooth progress updates
- Package name display
- Size information (downloaded/total)

**Interface**:
```rust
pub struct DownloadProgressBar {
    bar: ProgressBar,
    start_time: Instant,
    bytes_downloaded: Arc<AtomicU64>,
}

impl DownloadProgressBar {
    pub fn new(name: &str, total: u64) -> Self;
    pub fn update(&self, bytes: u64);
    pub fn finish(&self);
    pub fn fail(&self, error: &str);
}
```

**Display Format** (similar to pacman):
```
firefox-developer-edition-148.0b13-1-x86_64           80.7 MiB  3.81 MiB/s 00:21 [████████████████████████████████████████████████] 100%
```

#### 1.3 Stage Tracker (`src/infra/progress/stage_tracker.rs`)
**Purpose**: Track and display operation stages (resolving, downloading, installing)

**Key Features**:
- Stage enumeration (Resolving, Downloading, Checking, Installing)
- Progress percentage per stage
- Stage completion messages
- Overall operation progress

**Interface**:
```rust
pub enum OperationStage {
    ResolvingDependencies,
    DownloadingPackages,
    CheckingIntegrity,
    InstallingPackages,
    CleaningUp,
}

pub struct StageTracker {
    current_stage: OperationStage,
    stages: Vec<OperationStage>,
}

impl StageTracker {
    pub fn new(stages: Vec<OperationStage>) -> Self;
    pub fn advance(&mut self);
    pub fn current_message(&self) -> String;
}
```

#### 1.4 Terminal Formatter (`src/infra/progress/formatter.rs`)
**Purpose**: Format output for professional terminal display

**Key Features**:
- Consistent column alignment
- Color support for different states
- Human-readable file sizes
- Time formatting (MM:SS)
- Progress bar styling

**Interface**:
```rust
pub struct TerminalFormatter {
    width: usize,
    use_colors: bool,
}

impl TerminalFormatter {
    pub fn format_download_line(&self, name: &str, size: u64, speed: f64, eta: Duration, progress: u8) -> String;
    pub fn format_size(&self, bytes: u64) -> String;
    pub fn format_speed(&self, bytes_per_sec: f64) -> String;
    pub fn format_eta(&self, duration: Duration) -> String;
}
```

### Phase 2: Enhanced Download System

#### 2.1 Update `src/infra/download.rs`
**Changes**:
- Integrate with `DownloadProgressBar`
- Support for multi-download coordination
- Speed calculation using moving average
- Proper progress updates during streaming

**New Interface**:
```rust
impl Downloader {
    pub async fn download_with_progress_bar(
        &mut self,
        url: &str,
        dest: &Path,
        progress: &DownloadProgressBar,
    ) -> Result<()>;
    
    pub async fn download_multiple(
        &mut self,
        packages: Vec<DownloadTask>,
        manager: &MultiProgressManager,
    ) -> Result<Vec<Result<PathBuf>>>;
}
```

### Phase 3: Workflow Integration

#### 3.1 Update `src/app/workflow.rs`
**Changes**:
- Add stage tracking for install operations
- Display package resolution progress
- Show download progress for all packages
- Display installation progress

**New Flow**:
```rust
pub async fn install(...) -> Result<()> {
    // 1. Show resolving stage
    tracker.set_stage(OperationStage::ResolvingDependencies);
    
    // 2. Download stage with multi-progress
    tracker.set_stage(OperationStage::DownloadingPackages);
    let mut manager = MultiProgressManager::new();
    for package in packages {
        let bar = manager.add_download_bar(&package.name, package.size);
        // Download with progress
    }
    
    // 3. Integrity checking
    tracker.set_stage(OperationStage::CheckingIntegrity);
    // Show checking progress
    
    // 4. Installation
    tracker.set_stage(OperationStage::InstallingPackages);
    // Show install progress
}
```

#### 3.2 Update `src/app/cross_install.rs`
**Changes**:
- Add progress tracking for cross-distro package downloads
- Show build progress for packages requiring compilation
- Display PKGBUILD generation progress

#### 3.3 Update `src/app/updater.rs`
**Changes**:
- Show update checking progress
- Display download progress for updates
- Show upgrade progress

### Phase 4: Command Integration

#### 4.1 Update `src/cli/commands/install.rs`
**Changes**:
- Initialize progress manager
- Pass progress context to workflow
- Handle progress cleanup on completion/error

#### 4.2 Update `src/cli/commands/update.rs`
**Changes**:
- Similar progress integration for update operations

### Phase 5: Configuration and Themes

#### 5.1 Progress Themes (`src/cli/render/progress_theme.rs`)
**Purpose**: Define visual styles for progress bars

**Themes**:
- **Classic**: pacman-style with brackets
- **Modern**: smooth bars with gradients
- **Minimal**: simple dots/spinners
- **Color**: full color support

**Interface**:
```rust
pub enum ProgressTheme {
    Classic,
    Modern,
    Minimal,
    Color,
}

pub struct ProgressThemeConfig {
    pub theme: ProgressTheme,
    pub use_colors: bool,
    pub show_eta: bool,
    pub show_speed: bool,
}
```

#### 5.2 Update `src/config.rs`
**Add Configuration Options**:
```toml
[progress]
# Progress bar theme: classic, modern, minimal, color
theme = "classic"

# Show download speed
show_speed = true

# Show estimated time of arrival
show_eta = true

# Use colors in progress bars
use_colors = true

# Number of concurrent downloads to show
max_concurrent_bars = 5
```

## Implementation Details

### Speed Calculation Algorithm
Use exponential moving average for smooth speed display:
```rust
struct SpeedCalculator {
    samples: VecDeque<(Instant, u64)>,
    last_speed: f64,
    alpha: f64, // Smoothing factor (0.1-0.3)
}

impl SpeedCalculator {
    pub fn update(&mut self, bytes: u64) -> f64 {
        // Add new sample
        self.samples.push_back((Instant::now(), bytes));
        
        // Remove old samples (older than 5 seconds)
        while self.samples.len() > 50 {
            self.samples.pop_front();
        }
        
        // Calculate speed using EMA
        let current_speed = /* calculate from samples */;
        self.last_speed = self.alpha * current_speed + (1.0 - self.alpha) * self.last_speed;
        self.last_speed
    }
}
```

### ETA Calculation
```rust
fn calculate_eta(remaining_bytes: u64, speed: f64) -> Duration {
    if speed > 0.0 {
        let seconds = remaining_bytes as f64 / speed;
        Duration::from_secs_f64(seconds)
    } else {
        Duration::MAX
    }
}
```

### Terminal Output Example

```
:: Synchronizing package databases...
 core is up to date
 extra is up to date
 multilib is up to date
:: Starting full system upgrade...
resolving dependencies...
looking for conflicting packages...

Packages (3) firefox-128.0-1  chromium-130.0-1  nodejs-22.0.0-1

Total Download Size:   245.8 MiB
Total Installed Size:  856.3 MiB
Net Upgrade Size:       12.4 MiB

:: Proceed with installation? [Y/n] Y
:: Retrieving packages...
 firefox-128.0-1-x86_64              85.2 MiB  4.21 MiB/s 00:20 [████████████████████████████████████████████████] 100%
 chromium-130.0-1-x86_64             118.6 MiB  3.95 MiB/s 00:30 [████████████████████████████████████████████████] 100%
 nodejs-22.0.0-1-x86_64              42.0 MiB  3.87 MiB/s 00:11 [████████████████████████████████████████████████] 100%
 Total (3/3)                         245.8 MiB  4.01 MiB/s 01:01 [████████████████████████████████████████████████] 100%
(3/3) checking keys in keyring                                                    [████████████████████████████████████████████████] 100%
(3/3) checking package integrity                                                  [████████████████████████████████████████████████] 100%
(3/3) loading package files                                                       [████████████████████████████████████████████████] 100%
(3/3) checking for file conflicts                                                 [████████████████████████████████████████████████] 100%
(1/3) installing firefox                                                          [████████████████████████████████████████████████] 100%
(2/3) installing chromium                                                         [████████████████████████████████████████████████] 100%
(3/3) installing nodejs                                                           [████████████████████████████████████████████████] 100%
```

## File Creation/Modification Summary

### New Files to Create
1. `src/infra/progress/mod.rs` - Progress module entry point
2. `src/infra/progress/multi_bar.rs` - Multi-progress bar manager
3. `src/infra/progress/download_bar.rs` - Download progress with speed/ETA
4. `src/infra/progress/stage_tracker.rs` - Operation stage tracking
5. `src/infra/progress/formatter.rs` - Terminal output formatter
6. `src/cli/render/progress_theme.rs` - Progress bar themes

### Files to Modify
1. `src/infra/download.rs` - Add multi-download support and progress integration
2. `src/app/workflow.rs` - Integrate progress tracking
3. `src/app/cross_install.rs` - Add progress for cross-distro operations
4. `src/app/updater.rs` - Add progress for update operations
5. `src/cli/commands/install.rs` - Initialize progress manager
6. `src/cli/commands/update.rs` - Add progress for updates
7. `src/config.rs` - Add progress configuration options
8. `src/backends/native/mod.rs` - Enhance with progress reporting

## Testing Strategy

1. **Unit Tests**:
   - Speed calculation accuracy
   - ETA calculation
   - Formatter output
   - Stage transitions

2. **Integration Tests**:
   - Multi-download coordination
   - Progress bar lifecycle
   - Error handling and cleanup

3. **Manual Testing**:
   - Single package install
   - Multiple package install
   - Large file downloads
   - Slow network conditions
   - Concurrent operations

## Dependencies

### Existing Dependencies (Already in Use)
- `indicatif` - Progress bars
- `termion` - Terminal handling

### Potential New Dependencies
- `console` - Alternative terminal handling (optional)
- `tokio` - Async operations (already in use)

## Migration Path

1. **Phase 1**: Implement core progress infrastructure (non-breaking)
2. **Phase 2**: Update download system (backward compatible)
3. **Phase 3**: Integrate into workflows (opt-in via config)
4. **Phase 4**: Enable by default after testing

## Success Criteria

- [ ] Multi-progress bar display for concurrent downloads
- [ ] Real-time speed calculation and display
- [ ] Accurate ETA estimation
- [ ] Professional terminal output matching pacman style
- [ ] Stage tracking for operations
- [ ] Configuration options for customization
- [ ] No performance degradation
- [ ] Proper error handling and cleanup
