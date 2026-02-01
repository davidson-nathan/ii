#!/bin/bash
#
# ii - Install It - Uninstaller

# set -e is removed to ensure the script doesn't stop halfway if a single file fails
# This ensures everything that CAN be deleted IS deleted in one run.

INSTALL_DIR="${INSTALL_DIR:-/usr/local/bin}"
MANDIR="${MANDIR:-/usr/local/share/man/man1}"

# System directories (require sudo)
SYSTEM_CONFIG_DIR="/etc/ii"
SYSTEM_DATA_DIR="/var/lib/ii"
SYSTEM_CACHE_DIR="/var/cache/ii"
SYSTEM_LOG_DIR="/var/log/ii"

# User directories (no sudo required)
USER_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/ii"
USER_DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/ii"
USER_CACHE_DIR="${XDG_CACHE_HOME:-$HOME/.cache}/ii"

RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
BLUE='\033[0;34m'
NC='\033[0m'

# Help function
show_help() {
    cat << EOF
ii - Install It - Uninstaller

Usage: ii-uninstall [OPTIONS]

Options:
  --help     Show this help message and exit
  --yes      Remove everything without prompting
  --system   Remove system-wide directories (requires sudo)
  --user     Remove user-local directories

Note: Configuration directories are preserved by default.
EOF
    exit 0
}

# Parse arguments
AUTO_CONFIRM=false
REMOVE_SYSTEM=false
REMOVE_USER=false

while [[ $# -gt 0 ]]; do
    case "$1" in
        --help)
            show_help
            ;;
        --yes)
            AUTO_CONFIRM=true
            shift
            ;;
        --system)
            REMOVE_SYSTEM=true
            shift
            ;;
        --user)
            REMOVE_USER=true
            shift
            ;;
        *)
            echo "Unknown option: $1"
            echo "Use --help for usage information"
            exit 1
            ;;
    esac
done

echo -e "${YELLOW}╔═══════════════════════════════════════╗${NC}"
echo -e "${YELLOW}║        ii - Install It Uninstaller    ║${NC}"
echo -e "${YELLOW}╚═══════════════════════════════════════╝${NC}"
echo ""

# Check what's installed
installed_list=()
[ -f "$INSTALL_DIR/ii" ] && installed_list+=("Binary ($INSTALL_DIR/ii)")
[ -f "$INSTALL_DIR/ii-uninstall" ] && installed_list+=("Uninstaller ($INSTALL_DIR/ii-uninstall)")
[ -f "$MANDIR/ii.1" ] && installed_list+=("Man page ($MANDIR/ii.1)")

# System directories
system_dirs=()
[ -d "$SYSTEM_CONFIG_DIR" ] && system_dirs+=("$SYSTEM_CONFIG_DIR")
[ -d "$SYSTEM_DATA_DIR" ] && system_dirs+=("$SYSTEM_DATA_DIR")
[ -d "$SYSTEM_CACHE_DIR" ] && system_dirs+=("$SYSTEM_CACHE_DIR")
[ -d "$SYSTEM_LOG_DIR" ] && system_dirs+=("$SYSTEM_LOG_DIR")

# User directories
user_dirs=()
[ -d "$USER_CONFIG_DIR" ] && user_dirs+=("$USER_CONFIG_DIR")
[ -d "$USER_DATA_DIR" ] && user_dirs+=("$USER_DATA_DIR")
[ -d "$USER_CACHE_DIR" ] && user_dirs+=("$USER_CACHE_DIR")

if [ ${#installed_list[@]} -eq 0 ] && [ ${#system_dirs[@]} -eq 0 ] && [ ${#user_dirs[@]} -eq 0 ]; then
    echo -e "${YELLOW}ii is not installed${NC}"
    exit 0
fi

echo -e "${BLUE}Components found:${NC}"
for item in "${installed_list[@]}"; do
    echo -e "  • $item"
done

if [ ${#system_dirs[@]} -gt 0 ]; then
    echo -e "  ${BLUE}System directories:${NC}"
    for dir in "${system_dirs[@]}"; do
        echo -e "    • $dir"
    done
fi

if [ ${#user_dirs[@]} -gt 0 ]; then
    echo -e "  ${BLUE}User directories:${NC}"
    for dir in "${user_dirs[@]}"; do
        echo -e "    • $dir"
    done
fi
echo ""

# Ask function
ask() {
    local prompt="$1"
    local default="$2"
    local options

    if [[ "$default" = "Y" ]]; then
        options="[Y/n]"
    else
        options="[y/N]"
    fi

    while true; do
        read -p "$prompt $options " -r
        echo

        if [[ -z "$REPLY" ]]; then
            REPLY="$default"
        fi

        case "$REPLY" in
            [Yy]*) return 0 ;;
            [Nn]*) return 1 ;;
            *) echo "Please answer yes or no." ;;
        esac
    done
}

# Ask about system directories if not specified
if [ ${#system_dirs[@]} -gt 0 ] && [ "$REMOVE_SYSTEM" = false ]; then
    if ask "Remove system-wide directories? (requires sudo)" "N"; then
        REMOVE_SYSTEM=true
    fi
fi

# Ask about user directories if not specified
if [ ${#user_dirs[@]} -gt 0 ] && [ "$REMOVE_USER" = false ]; then
    if ask "Remove user-local directories?" "N"; then
        REMOVE_USER=true
    fi
fi

# The ONE question for main components
if ! $AUTO_CONFIRM; then
    if ! ask "Remove main components now?" "Y"; then
        echo -e "${YELLOW}Uninstall cancelled${NC}"
        exit 0
    fi
fi

removed=0

# Helper to delete items
# We use '|| true' to ensure the script continues even if one delete fails
delete_item() {
    local target="$1"
    local name="$2"
    local use_sudo="${3:-false}"

    if [ -e "$target" ] || [ -L "$target" ]; then
        local cmd="rm -rf"
        if [ "$use_sudo" = true ]; then
            cmd="sudo rm -rf"
        fi
        $cmd "$target" 2>/dev/null || true
        if [ ! -e "$target" ] && [ ! -L "$target" ]; then
            echo -e "  ${GREEN}✓${NC} Removed $name"
            ((removed++))
        else
            echo -e "  ${RED}✗${NC} Failed to remove $name (check permissions)"
        fi
    fi
}

# Execute Deletion
delete_item "$INSTALL_DIR/ii" "Binary"
delete_item "$INSTALL_DIR/ii-uninstall" "Uninstaller"
delete_item "$MANDIR/ii.1" "Man page"

# Remove system directories if requested
if [ "$REMOVE_SYSTEM" = true ]; then
    echo ""
    echo -e "${BLUE}Removing system directories...${NC}"
    delete_item "$SYSTEM_CONFIG_DIR" "System config" true
    delete_item "$SYSTEM_DATA_DIR" "System data" true
    delete_item "$SYSTEM_CACHE_DIR" "System cache" true
    delete_item "$SYSTEM_LOG_DIR" "System logs" true
fi

# Remove user directories if requested
if [ "$REMOVE_USER" = true ]; then
    echo ""
    echo -e "${BLUE}Removing user directories...${NC}"
    delete_item "$USER_CONFIG_DIR" "User config"
    delete_item "$USER_DATA_DIR" "User data"
    delete_item "$USER_CACHE_DIR" "User cache"
fi

echo ""
if [ $removed -eq 0 ]; then
    echo -e "${YELLOW}No components were removed${NC}"
else
    echo -e "${GREEN}✔ Successfully uninstalled ($removed items removed)${NC}"
fi

# Show config message at the very end
if [ ${#system_dirs[@]} -gt 0 ] && [ "$REMOVE_SYSTEM" = false ]; then
    echo ""
    echo -e "${YELLOW}───────────────────────────────────────${NC}"
    echo -e "${YELLOW}Note: System directories preserved${NC}"
    echo -e "  ${BLUE}•${NC} $SYSTEM_CONFIG_DIR"
    echo -e "  ${BLUE}•${NC} $SYSTEM_DATA_DIR"
    echo -e "  ${BLUE}•${NC} $SYSTEM_CACHE_DIR"
    echo -e "  ${BLUE}•${NC} $SYSTEM_LOG_DIR"
    echo -e "  ${YELLOW}  Delete manually if needed: sudo rm -rf /etc/ii /var/lib/ii /var/cache/ii /var/log/ii${NC}"
fi

if [ ${#user_dirs[@]} -gt 0 ] && [ "$REMOVE_USER" = false ]; then
    echo ""
    echo -e "${YELLOW}───────────────────────────────────────${NC}"
    echo -e "${YELLOW}Note: User directories preserved${NC}"
    echo -e "  ${BLUE}•${NC} $USER_CONFIG_DIR"
    echo -e "  ${BLUE}•${NC} $USER_DATA_DIR"
    echo -e "  ${BLUE}•${NC} $USER_CACHE_DIR"
    echo -e "  ${YELLOW}  Delete manually if needed: rm -rf $USER_CONFIG_DIR $USER_DATA_DIR $USER_CACHE_DIR${NC}"
fi
