#!/bin/sh
# Create a mod with `ummp new` for one loader and Minecraft version, build it, and check
# that Gradle produced a jar. Usage: scripts/skeleton-build.sh <loader> <minecraft-version>
set -eu
loader="$1"
mc="$2"
out="${RUNNER_TEMP:-/tmp}/skeleton-$loader-$mc"
rm -rf "$out"
cargo run --quiet --locked -p ummp -- new --loader "$loader" --mc "$mc" \
  --mod-id demo_widget --name "Demo Widget" --package com.example.demowidget --out "$out"
cd "$out"
sh gradlew build --no-daemon --stacktrace
ls build/libs/*.jar
