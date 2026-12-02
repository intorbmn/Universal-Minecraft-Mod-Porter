#!/bin/sh
# Create a mod with `ummp new` for one loader and Minecraft version, build it, and check
# that Gradle produced a jar. Usage: scripts/skeleton-build.sh <loader> <minecraft-version> [offline]
set -eu
loader="$1"
mc="$2"
mode="${3:-}"
extra=""
[ "$mode" = offline ] && extra="--offline"
out="${RUNNER_TEMP:-/tmp}/skeleton-$loader-$mc$mode"
rm -rf "$out"
cargo run --quiet --locked -p ummp -- new --loader "$loader" --mc "$mc" \
  --mod-id demo_widget --name "Demo Widget" --package com.example.demowidget --out "$out" $extra
cd "$out"
sh gradlew build --no-daemon --stacktrace
ls build/libs/*.jar
