package pkg

import (
	"fmt"
	"strings"
	"time"

	"github.com/cryptrunner49/ii/internal/utils"
)

// PackageManager defines the interface for package management operations
type PackageManager struct {
	distro string
}

// NewPackageManager creates a new PackageManager instance
func NewPackageManager(distro string) *PackageManager {
	return &PackageManager{distro: distro}
}

// Distro returns the detected distribution
func (pm *PackageManager) Distro() string {
	return pm.distro
}

// getCommand maps the operation and distro to the appropriate package manager command
func (pm *PackageManager) getCommand(operation string, packages []string) (string, error) {
	pkgList := strings.Join(packages, " ")
	switch pm.distro {
	case "debian":
		return pm.debianCommand(operation, pkgList), nil
	case "fedora":
		return pm.fedoraCommand(operation, pkgList), nil
	case "arch":
		return pm.archCommand(operation, pkgList), nil
	case "opensuse":
		return pm.openSuseCommand(operation, pkgList), nil
	case "alpine":
		return pm.alpineCommand(operation, pkgList), nil
	default:
		return "", fmt.Errorf("unsupported distribution: %s", pm.distro)
	}
}

func (pm *PackageManager) debianCommand(operation, pkgList string) string {
	switch operation {
	case "install":
		return fmt.Sprintf("apt install %s -y", pkgList)
	case "remove":
		return fmt.Sprintf("apt remove %s -y", pkgList)
	case "update":
		if pkgList == "" {
			return "apt update"
		}
		return fmt.Sprintf("apt install %s -y", pkgList)
	}
	return ""
}

func (pm *PackageManager) fedoraCommand(operation, pkgList string) string {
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
	return ""
}

func (pm *PackageManager) archCommand(operation, pkgList string) string {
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
	return ""
}

func (pm *PackageManager) openSuseCommand(operation, pkgList string) string {
	switch operation {
	case "install":
		return fmt.Sprintf("zypper install %s", pkgList)
	case "remove":
		return fmt.Sprintf("zypper remove %s", pkgList)
	case "update":
		if pkgList == "" {
			return "zypper update"
		}
		return fmt.Sprintf("zypper update %s", pkgList)
	}
	return ""
}

func (pm *PackageManager) alpineCommand(operation, pkgList string) string {
	switch operation {
	case "install":
		return fmt.Sprintf("apk add %s", pkgList)
	case "remove":
		return fmt.Sprintf("apk del %s", pkgList)
	case "update":
		if pkgList == "" {
			return "apk update"
		}
		return fmt.Sprintf("apk add %s", pkgList)
	}
	return ""
}

// ExecuteOperation simulates executing the package management operation
func (pm *PackageManager) ExecuteOperation(operation string, packages []string) error {
	if operation == "install" || operation == "remove" {
		if len(packages) == 0 {
			return fmt.Errorf("package name(s) required for %s", operation)
		}
	}
	cmd, err := pm.getCommand(operation, packages)
	if err != nil {
		return err
	}
	utils.SimulateOperation(operation, packages, time.Sleep)
	fmt.Printf("Simulated command: %s\n", cmd)
	return nil
}
