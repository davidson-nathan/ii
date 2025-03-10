package main

import (
	"fmt"
	"os"
	"strings"
	"time"

	"golang.org/x/text/cases"
	"golang.org/x/text/language"

	"github.com/cryptrunner49/argonaut/parser"
)

// Version defines the current version of the tool
const Version = "v0.0.1"

// PackageManager defines the interface for package management operations
type PackageManager struct {
	distro string
}

// simulateOperation simulates a package operation with a loading animation
func simulateOperation(operation string, packages []string) {
	pkgList := strings.Join(packages, " ")
	if operation == "update" && len(packages) == 0 {
		fmt.Printf("Updating package lists: ")
	} else {
		opStr := ""
		switch operation {
		case "install":
			opStr = "Installing"
		case "remove":
			opStr = "Removing"
		case "update":
			opStr = "Updating"
		default:
			opStr = cases.Title(language.Und).String(operation)
		}
		fmt.Printf("%s %s: ", opStr, pkgList)
	}
	for i := 0; i < 3; i++ {
		fmt.Print(".")
		time.Sleep(500 * time.Millisecond) // Simulate work with delay
	}
	fmt.Println(" Done!")
}

// detectDistro simulates detecting the Linux distribution
func detectDistro() string {
	// In a real implementation, this would check /etc/os-release or similar
	return "debian" // Can be "fedora", "arch", "opensuse", "alpine", etc.
}

// getCommand maps the operation and distro to the appropriate package manager command
func (pm *PackageManager) getCommand(operation string, packages []string) string {
	pkgList := strings.Join(packages, " ")
	switch pm.distro {
	case "debian":
		switch operation {
		case "install":
			return fmt.Sprintf("apt install %s -y", pkgList)
		case "remove":
			return fmt.Sprintf("apt remove %s -y", pkgList)
		case "update":
			if pkgList == "" {
				return "apt update"
			}
			return fmt.Sprintf("apt install %s -y", pkgList) // Specific package update
		}
	case "fedora":
		switch operation {
		case "install":
			return fmt.Sprintf("dnf install %s -y", pkgList)
		case "remove":
			return fmt.Sprintf("dnf remove %s -y", pkgList)
		case "update":
			if pkgList == "" {
				return "dnf check-update"
			}
			return fmt.Sprintf("dnf install %s -y", pkgList)
		}
	case "arch":
		switch operation {
		case "install":
			return fmt.Sprintf("pacman -S %s --noconfirm", pkgList)
		case "remove":
			return fmt.Sprintf("pacman -R %s --noconfirm", pkgList)
		case "update":
			if pkgList == "" {
				return "pacman -Syu --noconfirm"
			}
			return fmt.Sprintf("pacman -S %s --noconfirm", pkgList)
		}
	default:
		return "unsupported distribution"
	}
	return ""
}

// executeOperation simulates executing the package management operation
func (pm *PackageManager) executeOperation(operation string, packages []string) error {
	if operation == "install" || operation == "remove" {
		if len(packages) == 0 {
			return fmt.Errorf("package name(s) required for %s", operation)
		}
	}
	// Pass the raw operation so simulateOperation can choose the correct wording.
	simulateOperation(operation, packages)
	// In a real implementation, this would execute the command via exec.Command
	cmd := pm.getCommand(operation, packages)
	fmt.Printf("Simulated command: %s\n", cmd)
	return nil
}

// run contains the core logic, returning an exit code and error for testing
func run(args []string) (int, error) {
	// Initialize the argument parser with stdout for usage output
	p := parser.NewParser(os.Stdout)
	p.SetProgramName("ii")

	// Define flags with short and long names as specified
	var verbose bool
	var showHelp bool
	var showVersion bool

	p.BoolVar(&showHelp, "h", "help", false, "Show help information")
	p.BoolVar(&showVersion, "v", "version", false, "Show version information")
	p.BoolVar(&verbose, "", "verbose", false, "Enable verbose output")

	// Parse command-line arguments (skip the program name)
	err := p.Parse(args[1:])
	if err != nil {
		if err == parser.ErrHelpRequested {
			// Usage is already printed by Parse when --help or -h is provided
			return 0, nil
		}
		fmt.Fprintf(os.Stderr, "Error: %v\n", err)
		return 1, err
	}

	// Check if no arguments were provided (only the program name)
	if len(args) == 1 {
		fmt.Println("No arguments provided.")
		p.Usage()
		return 0, nil
	}

	// Handle version flag (-v or --version)
	if showVersion {
		fmt.Printf("ii version %s\n", Version)
		return 0, nil
	}

	// Detect the distribution
	pm := &PackageManager{distro: detectDistro()}

	// Get positional arguments (bare commands and packages)
	posArgs := p.Args()

	// Valid operations
	validOps := map[string]bool{
		"install": true,
		"remove":  true,
		"update":  true,
	}

	// Process arguments
	var operation string
	var packages []string

	if len(posArgs) > 0 {
		// Check if the first argument is a valid operation
		if validOps[posArgs[0]] {
			operation = posArgs[0]
			packages = posArgs[1:] // Remaining args are packages
		} else {
			// Default to install if no valid operation is found
			operation = "install"
			packages = posArgs // All args are packages
		}
	}

	// Verbose output
	if verbose {
		fmt.Printf("Detected distribution: %s\n", pm.distro)
		fmt.Printf("Operation: %s, Packages: %v\n", operation, packages)
	}

	// Execute operation or handle errors
	if operation == "" {
		fmt.Println("Error: No operation or packages specified.")
		p.Usage()
		return 1, fmt.Errorf("no operation or packages specified")
	}

	err = pm.executeOperation(operation, packages)
	if err != nil {
		fmt.Printf("Error: %v\n", err)
		p.Usage()
		return 1, err
	}

	return 0, nil
}

func main() {
	// Pass os.Args directly to run
	exitCode, err := run(os.Args)
	if err != nil {
		os.Exit(exitCode)
	}
	os.Exit(exitCode)
}
