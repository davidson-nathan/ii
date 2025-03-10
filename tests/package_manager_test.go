package pkg

import (
	"fmt"
	"strings"
	"testing"
)

func TestNewPackageManager(t *testing.T) {
	distro := "debian"
	pm := NewPackageManager(distro)
	if pm.Distro() != distro {
		t.Errorf("NewPackageManager().Distro() = %q, want %q", pm.Distro(), distro)
	}
}

func TestDistro(t *testing.T) {
	distro := "fedora"
	pm := &PackageManager{distro: distro}
	if pm.Distro() != distro {
		t.Errorf("Distro() = %q, want %q", pm.Distro(), distro)
	}
}

func TestGetCommand(t *testing.T) {
	tests := []struct {
		name      string
		distro    string
		operation string
		packages  []string
		wantCmd   string
		wantErr   bool
	}{
		{
			name:      "debian install",
			distro:    "debian",
			operation: "install",
			packages:  []string{"vim", "cmake"},
			wantCmd:   "apt install vim cmake -y",
			wantErr:   false,
		},
		{
			name:      "debian remove",
			distro:    "debian",
			operation: "remove",
			packages:  []string{"vim"},
			wantCmd:   "apt remove vim -y",
			wantErr:   false,
		},
		{
			name:      "debian update all",
			distro:    "debian",
			operation: "update",
			packages:  []string{},
			wantCmd:   "apt update",
			wantErr:   false,
		},
		{
			name:      "debian update specific",
			distro:    "debian",
			operation: "update",
			packages:  []string{"vim"},
			wantCmd:   "apt install vim -y",
			wantErr:   false,
		},
		{
			name:      "fedora install",
			distro:    "fedora",
			operation: "install",
			packages:  []string{"vim"},
			wantCmd:   "dnf install vim -y",
			wantErr:   false,
		},
		{
			name:      "arch update all",
			distro:    "arch",
			operation: "update",
			packages:  []string{},
			wantCmd:   "pacman -Syu --noconfirm",
			wantErr:   false,
		},
		{
			name:      "unsupported distro",
			distro:    "alpine",
			operation: "install",
			packages:  []string{"vim"},
			wantCmd:   "",
			wantErr:   true,
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			pm := NewPackageManager(tt.distro)
			gotCmd, err := pm.getCommand(tt.operation, tt.packages)
			if (err != nil) != tt.wantErr {
				t.Errorf("getCommand() error = %v, wantErr %v", err, tt.wantErr)
				return
			}
			if gotCmd != tt.wantCmd {
				t.Errorf("getCommand() = %q, want %q", gotCmd, tt.wantCmd)
			}
		})
	}
}

func TestExecuteOperation(t *testing.T) {
	tests := []struct {
		name      string
		distro    string
		operation string
		packages  []string
		wantErr   bool
	}{
		{
			name:      "install with packages",
			distro:    "debian",
			operation: "install",
			packages:  []string{"vim"},
			wantErr:   false,
		},
		{
			name:      "install no packages",
			distro:    "debian",
			operation: "install",
			packages:  []string{},
			wantErr:   true,
		},
		{
			name:      "remove with packages",
			distro:    "debian",
			operation: "remove",
			packages:  []string{"vim"},
			wantErr:   false,
		},
		{
			name:      "remove no packages",
			distro:    "debian",
			operation: "remove",
			packages:  []string{},
			wantErr:   true,
		},
		{
			name:      "update with packages",
			distro:    "debian",
			operation: "update",
			packages:  []string{"vim"},
			wantErr:   false,
		},
		{
			name:      "update no packages",
			distro:    "debian",
			operation: "update",
			packages:  []string{},
			wantErr:   false,
		},
		{
			name:      "unsupported distro",
			distro:    "alpine",
			operation: "install",
			packages:  []string{"vim"},
			wantErr:   true,
		},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			pm := NewPackageManager(tt.distro)
			err := pm.ExecuteOperation(tt.operation, tt.packages)
			if (err != nil) != tt.wantErr {
				t.Errorf("ExecuteOperation() error = %v, wantErr %v", err, tt.wantErr)
			}
			if err != nil && tt.wantErr {
				expectedErr := fmt.Sprintf("package name(s) required for %s", tt.operation)
				if tt.distro == "alpine" {
					expectedErr = "unsupported distribution: alpine"
				}
				if !strings.Contains(err.Error(), expectedErr) {
					t.Errorf("ExecuteOperation() error = %q, want %q", err.Error(), expectedErr)
				}
			}
		})
	}
}
