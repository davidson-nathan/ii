package main

import (
	"fmt"
	"os"

	"github.com/cryptrunner49/argonaut/parser"
	"github.com/cryptrunner49/ii/internal/pkg"
	"github.com/cryptrunner49/ii/internal/tui"
	"github.com/cryptrunner49/ii/internal/utils"
)

// Version defines the current version of the tool
const Version = "v0.0.1"

// Config holds the command-line flag values
type Config struct {
	Verbose     bool
	ShowHelp    bool
	ShowVersion bool
	// New demo mode flag (when true, run the loading animation demo)
	Demo bool
	// Animation style for demo mode (default "dots")
	Animation string
	// Process type for demo mode (fetch, install, compute)
	Process string
	// Optional name to greet at the end of demo mode.
	Name string
}

// run contains the core logic, returning an exit code and error for testing
func run(args []string) (int, error) {
	p := parser.NewParser(os.Stdout)
	p.SetProgramName("ii")

	config := Config{}
	p.BoolVar(&config.ShowHelp, "h", "help", false, "Show help information")
	p.BoolVar(&config.ShowVersion, "v", "version", false, "Show version information")
	p.BoolVar(&config.Verbose, "", "verbose", false, "Enable verbose output")

	// New flags for the demo mode:
	p.BoolVar(&config.Demo, "", "demo", false, "Run loading animation demo")
	p.StringVar(&config.Animation, "a", "animation", "dots", "Choose animation style: dots, moon, bar, rainbow, bouncing, typing, pacman, snake, moving_dots")
	p.StringVar(&config.Process, "p", "process", "fetch", "Choose process type: fetch, install, compute")
	p.StringVar(&config.Name, "n", "name", "", "Set a custom name")

	if err := p.Parse(args[1:]); err != nil {
		if err == parser.ErrHelpRequested {
			return 0, nil
		}
		return 1, fmt.Errorf("parsing arguments: %w", err)
	}

	// No positional arguments provided.
	if len(args) == 1 {
		fmt.Println("No arguments provided.")
		p.Usage()
		return 0, nil
	}

	if config.ShowVersion {
		fmt.Printf("ii version %s\n", Version)
		return 0, nil
	}

	// --- DEMO MODE ---
	// If the demo flag is provided, run the loading animation demo.
	if config.Demo {
		tui.RunDemo(config.Animation, config.Process)
		if config.Name != "" {
			fmt.Printf("Hello, %s!\n", config.Name)
		} else {
			fmt.Println("Hello, world!")
		}
		if config.Verbose {
			fmt.Println("Verbose mode enabled.")
		}
		return 0, nil
	}
	// --- END DEMO MODE ---

	// Otherwise run the package manager functionality.
	pm := pkg.NewPackageManager(utils.DetectDistro())
	posArgs := p.Args()

	operation, packages := parseArgs(posArgs)
	if config.Verbose {
		fmt.Printf("Detected distribution: %s\n", pm.Distro())
		fmt.Printf("Operation: %s, Packages: %v\n", operation, packages)
	}

	if operation == "" {
		fmt.Println("Error: No operation or packages specified.")
		p.Usage()
		return 1, fmt.Errorf("no operation or packages specified")
	}

	if err := pm.ExecuteOperation(operation, packages); err != nil {
		fmt.Printf("Error: %v\n", err)
		p.Usage()
		return 1, err
	}

	return 0, nil
}

// parseArgs determines the operation and package list from positional arguments
func parseArgs(args []string) (string, []string) {
	validOps := map[string]bool{
		"install": true,
		"remove":  true,
		"update":  true,
	}
	if len(args) == 0 {
		return "", nil
	}
	if validOps[args[0]] {
		return args[0], args[1:]
	}
	return "install", args
}

func main() {
	exitCode, err := run(os.Args)
	if err != nil {
		fmt.Fprintf(os.Stderr, "Error: %v\n", err)
	}
	os.Exit(exitCode)
}
