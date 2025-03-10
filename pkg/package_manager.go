package pkg

import (
	"fmt"
	"strings"

	"github.com/cryptrunner49/ii/utils"
)

// PackageManager defines the interface for package management operations
type PackageManager struct {
	Distro string
}

// getCommand maps the operation and distro to the appropriate package manager command
func (pm *PackageManager) getCommand(operation string, packages []string) string {
	pkgList := strings.Join(packages, " ")
	switch pm.Distro {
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
func (pm *PackageManager) ExecuteOperation(operation string, packages []string) error {
	if operation == "install" || operation == "remove" {
		if len(packages) == 0 {
			return fmt.Errorf("package name(s) required for %s", operation)
		}
	}
	// Pass the raw operation so simulateOperation can choose the correct wording.
	utils.SimulateOperation(operation, packages)
	// In a real implementation, this would execute the command via exec.Command
	cmd := pm.getCommand(operation, packages)
	fmt.Printf("Simulated command: %s\n", cmd)
	return nil
}
