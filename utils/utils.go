package utils

import (
	"fmt"
	"strings"
	"time"

	"golang.org/x/text/cases"
	"golang.org/x/text/language"
)

// SimulateOperation simulates a package operation with a loading animation
func SimulateOperation(operation string, packages []string) {
	pkgList := strings.Join(packages, " ")
	msg := formatOperationMessage(operation, pkgList)
	fmt.Print(msg)
	for i := 0; i < 3; i++ {
		fmt.Print(".")
		time.Sleep(500 * time.Millisecond) // Simulate work with delay
	}
	fmt.Println(" Done!")
}

// formatOperationMessage formats the operation message based on the operation and packages
func formatOperationMessage(operation, pkgList string) string {
	if operation == "update" && pkgList == "" {
		return "Updating package lists: "
	}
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
	return fmt.Sprintf("%s %s: ", opStr, pkgList)
}

// DetectDistro simulates detecting the Linux distribution
func DetectDistro() string {
	// In a real implementation, this would check /etc/os-release or similar
	return "debian" // Can be "fedora", "arch", "opensuse", "alpine", etc.
}
