#!/usr/bin/env bash

# Script to update VSCode in ~/bin/VSCode-linux-x64
# Supports: --quiet (silent), --verbose (original), default (progress bar)

DOWNLOAD_URL="https://code.visualstudio.com/sha/download?build=stable&os=linux-x64"
INSTALL_DIR="$HOME/bin/VSCode-linux-x64"
TMP_DIR="/tmp/vscode-update"
ARCHIVE_NAME="vscode-latest.tar.gz"

# Parse flags
CURL_FLAGS="-L --progress-bar"
for arg in "$@"; do
    case "$arg" in
        --quiet)
            CURL_FLAGS="-L -sS"
            ;;
        --verbose)
            CURL_FLAGS="-L"
            ;;
    esac
done

# Create a temporary directory for the download and extraction
mkdir -p "$TMP_DIR"

# Download the latest VSCode archive
echo "Downloading latest VSCode..."
curl $CURL_FLAGS -o "$TMP_DIR/$ARCHIVE_NAME" "$DOWNLOAD_URL"

# Remove the old installation directory if it exists
if [ -d "$INSTALL_DIR" ]; then
    echo "Removing old VSCode installation..."
    rm -rf "$INSTALL_DIR"
fi

# Extract the new version to the install directory
echo "Extracting new VSCode..."
mkdir -p "$INSTALL_DIR"
tar -xzf "$TMP_DIR/$ARCHIVE_NAME" -C "$HOME/bin"

# Fix chrome-sandbox permissions for Electron/Chromium security
CHROME_SANDBOX="$INSTALL_DIR/chrome-sandbox"
if [ -f "$CHROME_SANDBOX" ]; then
    echo "Fixing chrome-sandbox permissions..."
    sudo chown root:root "$CHROME_SANDBOX"
    sudo chmod 4755 "$CHROME_SANDBOX"
fi

# Clean up the temporary files
echo "Cleaning up..."
rm -rf "$TMP_DIR"

echo "VSCode has been updated in $INSTALL_DIR"
