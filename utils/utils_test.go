package utils

import (
	"bytes"
	"os"
	"testing"
	"time"
)

// captureOutput captures stdout output for testing
func captureOutput(t *testing.T, fn func()) string {
	t.Helper()
	old := os.Stdout
	r, w, _ := os.Pipe()
	os.Stdout = w
	defer func() { os.Stdout = old }()

	fn()
	w.Close()
	var buf bytes.Buffer
	buf.ReadFrom(r)
	return buf.String()
}

func TestSimulateOperation(t *testing.T) {
	tests := []struct {
		name      string
		operation string
		packages  []string
		want      string
	}{
		{
			name:      "install single package",
			operation: "install",
			packages:  []string{"vim"},
			want:      "Installing vim: ... Done!\n",
		},
		{
			name:      "install multiple packages",
			operation: "install",
			packages:  []string{"vim", "cmake"},
			want:      "Installing vim cmake: ... Done!\n",
		},
		{
			name:      "remove package",
			operation: "remove",
			packages:  []string{"vim"},
			want:      "Removing vim: ... Done!\n",
		},
		{
			name:      "update no packages",
			operation: "update",
			packages:  []string{},
			want:      "Updating package lists: ... Done!\n",
		},
		{
			name:      "update specific package",
			operation: "update",
			packages:  []string{"vim"},
			want:      "Updating vim: ... Done!\n",
		},
		{
			name:      "unknown operation",
			operation: "upgrade",
			packages:  []string{"vim"},
			want:      "Upgrade vim: ... Done!\n",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			output := captureOutput(t, func() {
				SimulateOperation(tt.operation, tt.packages, func(d time.Duration) {})
			})

			if output != tt.want {
				t.Errorf("SimulateOperation() = %q, want %q", output, tt.want)
			}
		})
	}
}

func TestFormatOperationMessage(t *testing.T) {
	tests := []struct {
		name      string
		operation string
		pkgList   string
		want      string
	}{
		{
			name:      "install",
			operation: "install",
			pkgList:   "vim",
			want:      "Installing vim: ",
		},
		{
			name:      "remove",
			operation: "remove",
			pkgList:   "vim",
			want:      "Removing vim: ",
		},
		{
			name:      "update with packages",
			operation: "update",
			pkgList:   "vim",
			want:      "Updating vim: ",
		},
		{
			name:      "update no packages",
			operation: "update",
			pkgList:   "",
			want:      "Updating package lists: ",
		},
		{
			name:      "unknown operation",
			operation: "upgrade",
			pkgList:   "vim",
			want:      "Upgrade vim: ",
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			got := formatOperationMessage(tt.operation, tt.pkgList)
			if got != tt.want {
				t.Errorf("formatOperationMessage() = %q, want %q", got, tt.want)
			}
		})
	}
}

func TestDetectDistro(t *testing.T) {
	got := DetectDistro()
	want := "debian"
	if got != want {
		t.Errorf("DetectDistro() = %q, want %q", got, want)
	}
}
