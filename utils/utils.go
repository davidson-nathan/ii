package utils

import (
	"fmt"
	"strings"
	"time"

	"golang.org/x/text/cases"
	"golang.org/x/text/language"
)

// simulateOperation simulates a package operation with a loading animation
func SimulateOperation(operation string, packages []string) {
	pkgList := strings.Join(packages, " ")
	if operation == "update" && len(packages) == 0 {
		fmt.Printf("Updating package lists: ")
	} else {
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
		fmt.Printf("%s %s: ", opStr, pkgList)
	}
	for i := 0; i < 3; i++ {
		fmt.Print(".")
		time.Sleep(500 * time.Millisecond) // Simulate work with delay
	}
	fmt.Println(" Done!")
}

// detectDistro simulates detecting the Linux distribution
func DetectDistro() string {
	// In a real implementation, this would check /etc/os-release or similar
	return "debian" // Can be "fedora", "arch", "opensuse", "alpine", etc.
}
