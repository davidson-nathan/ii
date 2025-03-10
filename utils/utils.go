package utils

import (
	"bufio"
	"fmt"
	"os"
	"strings"
	"time"

	"golang.org/x/text/cases"
	"golang.org/x/text/language"
)

// SimulateOperation simulates a package operation with a loading animation
func SimulateOperation(operation string, packages []string, sleep func(time.Duration)) {
	pkgList := strings.Join(packages, " ")
	msg := formatOperationMessage(operation, pkgList)
	fmt.Print(msg)
	for i := 0; i < 3; i++ {
		fmt.Print(".")
		sleep(500 * time.Millisecond)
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

// DetectDistro detects the Linux distribution by reading /etc/os-release
func DetectDistro() string {
	file, err := os.Open("/etc/os-release")
	if err != nil {
		return "unknown"
	}
	defer file.Close()

	scanner := bufio.NewScanner(file)
	for scanner.Scan() {
		line := scanner.Text()
		if strings.HasPrefix(line, "ID=") {
			// Extract the ID value and return it
			return strings.Trim(strings.TrimPrefix(line, "ID="), "\"")
		}
	}

	if err := scanner.Err(); err != nil {
		return "unknown"
	}

	return "unknown"
}
