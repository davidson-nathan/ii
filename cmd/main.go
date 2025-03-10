package main

import (
	"fmt"
	"os"

	"github.com/cryptrunner49/argonaut/parser"
	"github.com/cryptrunner49/ii/pkg"
	"github.com/cryptrunner49/ii/utils"
)

// Version defines the current version of the tool
const Version = "v0.0.1"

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
	pm := &pkg.PackageManager{Distro: utils.DetectDistro()}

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
		fmt.Printf("Detected distribution: %s\n", pm.Distro)
		fmt.Printf("Operation: %s, Packages: %v\n", operation, packages)
	}

	// Execute operation or handle errors
	if operation == "" {
		fmt.Println("Error: No operation or packages specified.")
		p.Usage()
		return 1, fmt.Errorf("no operation or packages specified")
	}

	err = pm.ExecuteOperation(operation, packages)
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
