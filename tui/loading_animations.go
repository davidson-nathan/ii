package tui

import (
	"fmt"
	"strings"
	"time"
)

// ShowLoading dispatches to the correct animation function.
func ShowLoading(message, animation string, duration int) {
	switch animation {
	case "dots":
		LoadingDots(message, duration)
	case "moon":
		LoadingMoon(message, duration)
	case "bar":
		LoadingProgressBar(message, duration)
	case "rainbow":
		LoadingRainbowBar(message, duration)
	case "bouncing":
		LoadingBouncingDots(message, duration)
	case "typing":
		LoadingTypingEffect(message, duration)
	case "pacman":
		LoadingPacman(message, duration)
	case "snake":
		LoadingSnake(message, duration)
	case "moving_dots":
		LoadingMovingDots(message, duration)
	default:
		fmt.Println("Invalid animation type! Using default: dots.")
		LoadingDots(message, duration)
	}
}

// LoadingDots prints a dot for every 100ms over the given duration.
func LoadingDots(message string, duration int) {
	fmt.Print(message)
	ticker := time.NewTicker(100 * time.Millisecond)
	defer ticker.Stop()
	end := time.Now().Add(time.Duration(duration) * time.Second)
	for time.Now().Before(end) {
		fmt.Print(".")
		<-ticker.C
	}
	fmt.Println(" Done!")
}

// LoadingMoon cycles through moon phase emojis.
func LoadingMoon(message string, duration int) {
	phases := []string{"🌑", "🌒", "🌓", "🌔", "🌕", "🌖", "🌗", "🌘"}
	ticker := time.NewTicker(200 * time.Millisecond)
	defer ticker.Stop()
	end := time.Now().Add(time.Duration(duration) * time.Second)
	i := 0
	for time.Now().Before(end) {
		fmt.Printf("\r%s %s", message, phases[i%len(phases)])
		i++
		<-ticker.C
	}
	fmt.Printf("\rDone!%s\n", strings.Repeat(" ", len(message)+2))
}

// LoadingProgressBar displays a standard progress bar.
func LoadingProgressBar(message string, duration int) {
	total := 100
	sleepDuration := time.Duration(duration*10) * time.Millisecond
	for i := 0; i <= total; i++ {
		bar := strings.Repeat("█", i) + strings.Repeat(" ", total-i)
		fmt.Printf("\r[%s] %d%% %s", bar, i, message)
		time.Sleep(sleepDuration)
	}
	fmt.Printf("\rCompleted!%s\n", strings.Repeat(" ", len(message)+total+10))
}

// LoadingRainbowBar displays a rainbow-colored progress bar.
func LoadingRainbowBar(message string, duration int) {
	total := 100
	sleepDuration := time.Duration(duration*10) * time.Millisecond
	// Define colored bubble using ANSI escape codes:
	colors := []string{
		"\033[38;5;196m●\033[0m", // Red
		"\033[38;5;208m●\033[0m", // Orange
		"\033[38;5;226m●\033[0m", // Yellow
		"\033[38;5;46m●\033[0m",  // Green
		"\033[38;5;27m●\033[0m",  // Blue
		"\033[38;5;93m●\033[0m",  // Purple
	}
	for i := 0; i <= total; i++ {
		color := colors[i%len(colors)]
		bar := strings.Repeat("█", i) + strings.Repeat(" ", total-i)
		fmt.Printf("\r%s [%s] %d%% %s", color, bar, i, message)
		time.Sleep(sleepDuration)
	}
	fmt.Printf("\rCompleted!%s\n", strings.Repeat(" ", len(message)+total+10))
}

// LoadingBouncingDots displays a bouncing dots spinner.
func LoadingBouncingDots(message string, duration int) {
	ticks := []string{"⠁", "⠂", "⠄", "⡀", "⢀", "⠠", "⠐", "⠈"}
	ticker := time.NewTicker(150 * time.Millisecond)
	defer ticker.Stop()
	end := time.Now().Add(time.Duration(duration) * time.Second)
	i := 0
	for time.Now().Before(end) {
		fmt.Printf("\r%s %s", ticks[i%len(ticks)], message)
		i++
		<-ticker.C
	}
	fmt.Println("\rDone!")
}

// LoadingTypingEffect simulates a typing effect.
func LoadingTypingEffect(message string, duration int) {
	var typed string
	for _, c := range message {
		typed += string(c)
		fmt.Printf("\r%s", typed)
		time.Sleep(100 * time.Millisecond)
	}
	time.Sleep(time.Duration(duration) * time.Second)
	fmt.Printf("\rDone!\n")
}

// LoadingPacman displays a Pac-Man animation that moves across the screen and eats dots.
func LoadingPacman(message string, duration int) {
	fieldWidth := 30    // Width of the field
	pacmanLength := 5   // Length of Pac-Man
	start := time.Now() // Start time for the animation
	ticker := time.NewTicker(100 * time.Millisecond)
	defer ticker.Stop()

	// ANSI escape codes for color and bold
	darkYellow := "\033[38;5;214m" // Dark yellow/orange (Pac-Man)
	white := "\033[97m"            // White (for the dots)
	reset := "\033[0m"             // Reset to default color and style

	// Initialize the field with dots (representing the space Pac-Man will eat)
	field := make([]rune, fieldWidth)
	for i := 0; i < fieldWidth; i++ {
		field[i] = '.' // Initially, the field is filled with dots
	}

	for time.Since(start) < time.Duration(duration)*time.Second {
		pos := int(time.Since(start).Milliseconds()/150) % fieldWidth // Position of Pac-Man

		// Update the field based on Pac-Man's position
		startIndex := 0
		if pos >= pacmanLength-1 {
			startIndex = pos - pacmanLength + 1 // Adjust starting index for Pac-Man's movement
		}

		// Loop through the positions and set the Pac-Man's trail and the dots
		for i := startIndex; i <= pos && i < fieldWidth; i++ {
			if i == pos {
				// Make Pac-Man appear (either 'C' or 'c') in dark yellow
				if i%2 == 0 {
					field[i] = 'C' // Pac-Man's mouth
				} else {
					field[i] = 'c' // Pac-Man's mouth (alternate)
				}
			} else if i < pos {
				// Remove the dots (Pac-Man has eaten them)
				field[i] = ' ' // Clear the dot when Pac-Man eats it
			}
		}

		// Print the field with Pac-Man eating the dots
		// Color the dots white and Pac-Man dark yellow
		var output string
		for _, ch := range field {
			if ch == '.' {
				output += white + string(ch) // Set dots to white
			} else {
				output += darkYellow + string(ch) // Set Pac-Man to dark yellow
			}
		}
		fmt.Printf("\r%s %s%s", message, output, reset)
		<-ticker.C
	}

	// End of the animation
	fmt.Println("\rDone!")
}

// LoadingSnake simulates a snake moving horizontally.
func LoadingSnake(message string, duration int) {
	fieldWidth := 30
	snakeLength := 5
	start := time.Now()
	ticker := time.NewTicker(100 * time.Millisecond)
	defer ticker.Stop()
	for time.Since(start) < time.Duration(duration)*time.Second {
		pos := int(time.Since(start).Milliseconds()/150) % fieldWidth
		field := make([]rune, fieldWidth)
		for i := 0; i < fieldWidth; i++ {
			field[i] = ' '
		}
		startIndex := 0
		if pos >= snakeLength-1 {
			startIndex = pos - snakeLength + 1
		}
		for i := startIndex; i <= pos && i < fieldWidth; i++ {
			if i == pos {
				field[i] = '■'
			} else {
				field[i] = '□'
				//field[i] = '▣'
				//field[i] = '▤'
			}
		}
		fmt.Printf("\r%s %s", message, string(field))
		<-ticker.C
	}
	fmt.Println("\rDone!")
}

// LoadingMovingDots displays dots moving across a fixed-width field.
func LoadingMovingDots(message string, duration int) {
	fieldWidth := 50
	start := time.Now()
	ticker := time.NewTicker(100 * time.Millisecond)
	defer ticker.Stop()
	for time.Since(start) < time.Duration(duration)*time.Second {
		progress := time.Since(start).Seconds() / float64(duration)
		pos := int(progress * float64(fieldWidth))
		field := make([]rune, fieldWidth)
		for i := 0; i < fieldWidth; i++ {
			field[i] = ' '
		}
		if pos < fieldWidth {
			field[pos] = '.'
		}
		if pos+1 < fieldWidth {
			field[pos+1] = '.'
		}
		fmt.Printf("\r%s %s", message, string(field))
		<-ticker.C
	}
	fmt.Println("\rDone!")
}

// RunDemo dispatches a simulated process based on the process type.
func RunDemo(animation, process string) {
	switch process {
	case "fetch":
		ShowLoading("Fetching data...", animation, 3)
		fmt.Println("✅ Data successfully retrieved!")
	case "install":
		ShowLoading("Downloading package...", animation, 2)
		ShowLoading("Installing...", animation, 3)
		ShowLoading("Finalizing setup...", animation, 2)
		fmt.Println("✅ Installation complete!")
	case "compute":
		ShowLoading("Performing calculations...", animation, 4)
		ShowLoading("Optimizing results...", animation, 3)
		fmt.Println("✅ Computation finished!")
	default:
		fmt.Println("Invalid process type! Using default: fetch.")
		ShowLoading("Fetching data...", animation, 3)
		fmt.Println("✅ Data successfully retrieved!")
	}
}
