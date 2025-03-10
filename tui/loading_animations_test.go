package tui

import (
	"bytes"
	"io"
	"os"
	"strings"
	"testing"
)

// captureOutput redirects stdout while f runs and returns the captured output.
func captureOutput(f func()) string {
	old := os.Stdout
	r, w, _ := os.Pipe()
	os.Stdout = w

	f()

	w.Close()
	var buf bytes.Buffer
	io.Copy(&buf, r)
	os.Stdout = old
	return buf.String()
}

func normalizeOutput(output string) string {
	// Remove carriage returns for consistent testing.
	return strings.ReplaceAll(output, "\r", "")
}

func TestLoadingDots(t *testing.T) {
	output := captureOutput(func() {
		LoadingDots("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, " Done!") {
		t.Errorf("LoadingDots output does not contain ' Done!': %q", output)
	}
	if !strings.HasPrefix(output, "Test") {
		t.Errorf("LoadingDots output does not start with the message 'Test': %q", output)
	}
}

func TestLoadingMoon(t *testing.T) {
	output := captureOutput(func() {
		LoadingMoon("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingMoon output does not contain 'Done!': %q", output)
	}
}

func TestLoadingProgressBar(t *testing.T) {
	output := captureOutput(func() {
		// Using a zero duration makes the sleep time zero.
		LoadingProgressBar("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Completed!") {
		t.Errorf("LoadingProgressBar output does not contain 'Completed!': %q", output)
	}
}

func TestLoadingRainbowBar(t *testing.T) {
	output := captureOutput(func() {
		LoadingRainbowBar("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Completed!") {
		t.Errorf("LoadingRainbowBar output does not contain 'Completed!': %q", output)
	}
}

func TestLoadingBouncingDots(t *testing.T) {
	output := captureOutput(func() {
		LoadingBouncingDots("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingBouncingDots output does not contain 'Done!': %q", output)
	}
}

func TestLoadingTypingEffect(t *testing.T) {
	output := captureOutput(func() {
		LoadingTypingEffect("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingTypingEffect output does not contain 'Done!': %q", output)
	}
}

func TestLoadingPacman(t *testing.T) {
	output := captureOutput(func() {
		LoadingPacman("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingPacman output does not contain 'Done!': %q", output)
	}
}

func TestLoadingSnake(t *testing.T) {
	output := captureOutput(func() {
		LoadingSnake("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingSnake output does not contain 'Done!': %q", output)
	}
}

func TestLoadingMovingDots(t *testing.T) {
	output := captureOutput(func() {
		LoadingMovingDots("Test", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Done!") {
		t.Errorf("LoadingMovingDots output does not contain 'Done!': %q", output)
	}
}

func TestShowLoadingValidAnimation(t *testing.T) {
	output := captureOutput(func() {
		ShowLoading("Test", "dots", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, " Done!") {
		t.Errorf("ShowLoading (valid animation) output does not contain ' Done!': %q", output)
	}
}

func TestShowLoadingInvalidAnimation(t *testing.T) {
	output := captureOutput(func() {
		ShowLoading("Test", "nonexistent", 0)
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Invalid animation type! Using default: dots.") {
		t.Errorf("ShowLoading (invalid animation) output does not contain the default error message: %q", output)
	}
	if !strings.Contains(output, " Done!") {
		t.Errorf("ShowLoading (invalid animation) output does not contain ' Done!': %q", output)
	}
}

func TestRunDemoFetch(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping long-running RunDemo fetch test in short mode.")
	}
	output := captureOutput(func() {
		RunDemo("dots", "fetch")
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "✅ Data successfully retrieved!") {
		t.Errorf("RunDemo (fetch) did not indicate success: %q", output)
	}
}

func TestRunDemoInstall(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping long-running RunDemo install test in short mode.")
	}
	output := captureOutput(func() {
		RunDemo("dots", "install")
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "✅ Installation complete!") {
		t.Errorf("RunDemo (install) did not indicate success: %q", output)
	}
}

func TestRunDemoCompute(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping long-running RunDemo compute test in short mode.")
	}
	output := captureOutput(func() {
		RunDemo("dots", "compute")
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "✅ Computation finished!") {
		t.Errorf("RunDemo (compute) did not indicate success: %q", output)
	}
}

func TestRunDemoInvalidProcess(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping long-running RunDemo invalid process test in short mode.")
	}
	output := captureOutput(func() {
		RunDemo("dots", "invalid")
	})
	output = normalizeOutput(output)
	if !strings.Contains(output, "Invalid process type! Using default: fetch.") {
		t.Errorf("RunDemo (invalid process) did not display the default process message: %q", output)
	}
	if !strings.Contains(output, "✅ Data successfully retrieved!") {
		t.Errorf("RunDemo (invalid process) did not indicate success: %q", output)
	}
}
