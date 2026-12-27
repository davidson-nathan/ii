#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ $# == 1 ]] || { echo "Expected one Docker test target" >&2; exit 2; }
case "$1" in
  all|build)
    for distro in debian ubuntu arch fedora; do
      if [[ $1 == build ]]; then
        bash scripts/docker-test.sh "build-$distro"
      else
        bash scripts/docker-test.sh "$distro"
      fi
    done
    exit 0 ;;
  quality|sources) distro=debian; features=cli,output-capture ;;
  debian|ubuntu|build-debian|build-ubuntu) distro=${1#build-}; features=dpkg,flatpak,output-capture ;;
  arch|build-arch) distro=arch; features=alpm,flatpak,output-capture ;;
  fedora|build-fedora) distro=fedora; features=rpm,flatpak,output-capture ;;
  *) echo "Expected quality, sources, build, all, debian, ubuntu, arch or fedora" >&2; exit 2 ;;
esac
docker info >/dev/null
image="ii-test:$distro-${features//,/-}"
docker build -f docker/Dockerfile --build-arg "DISTRO=$distro" \
  --build-arg "FEATURES=$features" -t "$image" .
[[ $1 != build-* ]] || exit 0
options=()
case "$1" in
  quality) options+=(--network none) ;;
  sources) options+=(--user tester --env HOME=/home/tester --cap-drop ALL) ;;
esac
exec docker run --rm --init "${options[@]}" "$image" "$1"
