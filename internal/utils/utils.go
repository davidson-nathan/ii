package utils

import (
	"bufio"
	"os"
	"strings"
)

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
