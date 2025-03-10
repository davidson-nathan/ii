package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"
)

// TestMainNoArgs tests the behavior when no arguments are provided (shows help)
func TestMainNoArgs(t *testing.T) {
	// Capture output
	old := os.Stdout                   // Save original stdout
	defer func() { os.Stdout = old }() // Restore after test
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with only program name
	args := []string{"ii"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "No arguments provided.") || !strings.Contains(output, "Usage of ii") {
		t.Errorf("expected help message, got: %s", output)
	}
}

// TestHelpFlag tests the -h and --help flags
func TestHelpFlag(t *testing.T) {
	tests := []struct {
		flag string
	}{
		{"-h"},
		{"--help"},
	}

	for _, tt := range tests {
		t.Run(tt.flag, func(t *testing.T) {
			// Capture output
			old := os.Stdout
			defer func() { os.Stdout = old }()
			r, w, _ := os.Pipe()
			os.Stdout = w

			// Simulate running with help flag
			args := []string{"ii", tt.flag}
			exitCode, err := run(args)

			// Close writer and read output
			w.Close()
			var buf bytes.Buffer
			buf.ReadFrom(r)

			// Check results
			if exitCode != 0 {
				t.Errorf("expected exit code 0, got %d", exitCode)
			}
			if err != nil {
				t.Errorf("expected no error, got %v", err)
			}
			output := buf.String()
			if !strings.Contains(output, "Usage of ii") {
				t.Errorf("expected help message, got: %s", output)
			}
		})
	}
}

// TestVersionFlag tests the -v and --version flags
func TestVersionFlag(t *testing.T) {
	tests := []struct {
		flag string
	}{
		{"-v"},
		{"--version"},
	}

	for _, tt := range tests {
		t.Run(tt.flag, func(t *testing.T) {
			// Capture output
			old := os.Stdout
			defer func() { os.Stdout = old }()
			r, w, _ := os.Pipe()
			os.Stdout = w

			// Simulate running with version flag
			args := []string{"ii", tt.flag}
			exitCode, err := run(args)

			// Close writer and read output
			w.Close()
			var buf bytes.Buffer
			buf.ReadFrom(r)

			// Check results
			if exitCode != 0 {
				t.Errorf("expected exit code 0, got %d", exitCode)
			}
			if err != nil {
				t.Errorf("expected no error, got %v", err)
			}
			output := buf.String()
			expected := fmt.Sprintf("ii version %s\n", Version)
			if output != expected {
				t.Errorf("expected %q, got %q", expected, output)
			}
		})
	}
}

// TestInstallCommand tests the install command with multiple packages
func TestInstallCommand(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with install command
	args := []string{"ii", "install", "vim", "cmake"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Installing vim cmake:") || !strings.Contains(output, "apt install vim cmake -y") {
		t.Errorf("expected install output, got: %s", output)
	}
}

// TestDefaultInstall tests defaulting to install with bare package names
func TestDefaultInstall(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with bare packages
	args := []string{"ii", "vim", "cmake"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Installing vim cmake:") || !strings.Contains(output, "apt install vim cmake -y") {
		t.Errorf("expected install output, got: %s", output)
	}
}

// TestRemoveCommand tests the remove command
func TestRemoveCommand(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with remove command
	args := []string{"ii", "remove", "vim"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Removing vim:") || !strings.Contains(output, "apt remove vim -y") {
		t.Errorf("expected remove output, got: %s", output)
	}
}

// TestUpdateAll tests the update command with no packages (updates all)
func TestUpdateAll(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with update command
	args := []string{"ii", "update"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Updating package lists:") || !strings.Contains(output, "apt update") {
		t.Errorf("expected update all output, got: %s", output)
	}
}

// TestUpdateSpecific tests the update command with a specific package
func TestUpdateSpecific(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with update command and package
	args := []string{"ii", "update", "vim"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Updating vim:") || !strings.Contains(output, "apt install vim -y") {
		t.Errorf("expected update specific output, got: %s", output)
	}
}

// TestVerboseFlag tests the --verbose flag with an operation
func TestVerboseFlag(t *testing.T) {
	// Capture output
	old := os.Stdout
	defer func() { os.Stdout = old }()
	r, w, _ := os.Pipe()
	os.Stdout = w

	// Simulate running with verbose flag
	args := []string{"ii", "--verbose", "install", "vim"}
	exitCode, err := run(args)

	// Close writer and read output
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)

	// Check results
	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	output := buf.String()
	if !strings.Contains(output, "Detected distribution: debian") || !strings.Contains(output, "Operation: install, Packages: [vim]") {
		t.Errorf("expected verbose output, got: %s", output)
	}
}

// TestErrorNoPackages tests error handling when no packages are provided for install/remove
func TestErrorNoPackages(t *testing.T) {
	tests := []string{"install", "remove"}

	for _, op := range tests {
		t.Run(op, func(t *testing.T) {
			// Capture output
			old := os.Stdout
			defer func() { os.Stdout = old }()
			r, w, _ := os.Pipe()
			os.Stdout = w

			// Simulate running with operation but no packages
			args := []string{"ii", op}
			exitCode, err := run(args)

			// Close writer and read output
			w.Close()
			var buf bytes.Buffer
			buf.ReadFrom(r)

			// Check results
			if exitCode != 1 {
				t.Errorf("expected exit code 1, got %d", exitCode)
			}
			if err == nil {
				t.Errorf("expected an error, got nil")
			}
			output := buf.String()
			expectedErr := fmt.Sprintf("package name(s) required for %s", op)
			if !strings.Contains(output, expectedErr) || !strings.Contains(output, "Usage of ii") {
				t.Errorf("expected error and usage, got: %s", output)
			}
		})
	}
}
