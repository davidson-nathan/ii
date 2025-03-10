package main

import (
	"bytes"
	"fmt"
	"os"
	"strings"
	"testing"
)

// captureOutput is a helper function to reduce code duplication
func captureOutput(t *testing.T, fn func() (int, error)) (string, int, error) {
	t.Helper()
	old := os.Stdout
	r, w, err := os.Pipe()
	if err != nil {
		t.Fatalf("Failed to create pipe: %v", err)
	}
	os.Stdout = w
	defer func() { os.Stdout = old }()

	exitCode, err := fn()
	w.Close()
	var buf bytes.Buffer
	_, errRead := buf.ReadFrom(r)
	if errRead != nil {
		t.Fatalf("Failed to read output: %v", errRead)
	}
	return buf.String(), exitCode, err
}

// TestMainNoArgs tests the behavior when no arguments are provided
func TestMainNoArgs(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "No arguments provided.") || !strings.Contains(output, "Usage of ii") {
		t.Errorf("expected help message, got: %q", output)
	}
}

// TestHelpFlag tests the -h and --help flags
func TestHelpFlag(t *testing.T) {
	tests := []string{"-h", "--help"}
	for _, flag := range tests {
		t.Run(flag, func(t *testing.T) {
			output, exitCode, err := captureOutput(t, func() (int, error) {
				return run([]string{"ii", flag})
			})

			if exitCode != 0 {
				t.Errorf("expected exit code 0, got %d", exitCode)
			}
			if err != nil {
				t.Errorf("expected no error, got %v", err)
			}
			if !strings.Contains(output, "Usage of ii") {
				t.Errorf("expected help message, got: %q", output)
			}
		})
	}
}

// TestVersionFlag tests the -v and --version flags
func TestVersionFlag(t *testing.T) {
	tests := []string{"-v", "--version"}
	for _, flag := range tests {
		t.Run(flag, func(t *testing.T) {
			output, exitCode, err := captureOutput(t, func() (int, error) {
				return run([]string{"ii", flag})
			})

			if exitCode != 0 {
				t.Errorf("expected exit code 0, got %d", exitCode)
			}
			if err != nil {
				t.Errorf("expected no error, got %v", err)
			}
			expected := fmt.Sprintf("ii version %s\n", Version)
			if output != expected {
				t.Errorf("expected %q, got %q", expected, output)
			}
		})
	}
}

// TestInstallCommand tests the install command with multiple packages
func TestInstallCommand(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "install", "vim", "cmake"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Installing vim cmake:") || !strings.Contains(output, "apt install vim cmake -y") {
		t.Errorf("expected install output, got: %q", output)
	}
}

// TestDefaultInstall tests defaulting to install with bare package names
func TestDefaultInstall(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "vim", "cmake"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Installing vim cmake:") || !strings.Contains(output, "apt install vim cmake -y") {
		t.Errorf("expected install output, got: %q", output)
	}
}

// TestRemoveCommand tests the remove command
func TestRemoveCommand(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "remove", "vim"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Removing vim:") || !strings.Contains(output, "apt remove vim -y") {
		t.Errorf("expected remove output, got: %q", output)
	}
}

// TestUpdateAll tests the update command with no packages (updates all)
func TestUpdateAll(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "update"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Updating package lists:") || !strings.Contains(output, "apt update") {
		t.Errorf("expected update all output, got: %q", output)
	}
}

// TestUpdateSpecific tests the update command with a specific package
func TestUpdateSpecific(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "update", "vim"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Updating vim:") || !strings.Contains(output, "apt install vim -y") {
		t.Errorf("expected update specific output, got: %q", output)
	}
}

// TestVerboseFlag tests the --verbose flag with an operation
func TestVerboseFlag(t *testing.T) {
	output, exitCode, err := captureOutput(t, func() (int, error) {
		return run([]string{"ii", "--verbose", "install", "vim"})
	})

	if exitCode != 0 {
		t.Errorf("expected exit code 0, got %d", exitCode)
	}
	if err != nil {
		t.Errorf("expected no error, got %v", err)
	}
	if !strings.Contains(output, "Detected distribution: debian") || !strings.Contains(output, "Operation: install, Packages: [vim]") {
		t.Errorf("expected verbose output, got: %q", output)
	}
}

// TestErrorNoPackages tests error handling when no packages are provided for install/remove
func TestErrorNoPackages(t *testing.T) {
	tests := []string{"install", "remove"}
	for _, op := range tests {
		t.Run(op, func(t *testing.T) {
			output, exitCode, err := captureOutput(t, func() (int, error) {
				return run([]string{"ii", op})
			})

			if exitCode != 1 {
				t.Errorf("expected exit code 1, got %d", exitCode)
			}
			if err == nil {
				t.Errorf("expected an error, got nil")
			}
			expectedErr := fmt.Sprintf("package name(s) required for %s", op)
			if !strings.Contains(output, expectedErr) || !strings.Contains(output, "Usage of ii") {
				t.Errorf("expected error and usage, got: %q", output)
			}
		})
	}
}
