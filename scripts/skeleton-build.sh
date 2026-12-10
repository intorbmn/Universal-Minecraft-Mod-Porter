#!/bin/sh
# Create a mod with `ummp new` for one loader and Minecraft version, build it, and check
# that Gradle produced a jar.
# Usage: scripts/skeleton-build.sh <loader> <minecraft-version> [offline|features]
#   offline   use the bundled version table instead of the online lookup
#   features  add one of every feature kind (Phase 15.B) before building
set -eu
loader="$1"
mc="$2"
mode="${3:-}"
extra=""
[ "$mode" = offline ] && extra="--offline"
out="${RUNNER_TEMP:-/tmp}/skeleton-$loader-$mc$mode"
rm -rf "$out"
cargo build --quiet --locked -p ummp
ummp="$PWD/target/debug/ummp"
"$ummp" new --loader "$loader" --mc "$mc" \
  --mod-id demo_widget --name "Demo Widget" --package com.example.demowidget --out "$out" $extra
if [ "$mode" = features ]; then
  f() { "$ummp" feature "$@" --project "$out"; }
  # Minecraft 1.12-1.15 have no fire-resistant items; Fabric 1.14-1.15 has no "requires tool".
  tool="--set requires_tool=true"
  fire="--set fire_resistant=true"
  case "$mc" in
    1.12*|1.14*|1.15*)
      fire=""
      [ "$loader" = fabric ] && tool=""
      ;;
  esac
  f add block demo_block --set hardness=3 --set light=7 $tool --set color=#3080c0
  f add item demo_gem --set rarity=epic --set stack_size=16 $fire
  f add item demo_sword --set durability=250 --set stack_size=1
  f add recipe demo_shaped --set kind=shaped --set pattern=GG,GG --set "keys=G=demo_gem" --set result=demo_block
  f add recipe demo_shapeless --set kind=shapeless --set ingredients=minecraft:dirt,demo_gem --set result=demo_gem --set count=2
  f add creative_tab demo_tab --set "title=Demo Things"
  f add command demo_hello --set "reply=Hello from Demo Widget" --set permission=2
  f add command demo_ping
  # Every permission level, so each Permissions constant (1.21.11+) is compiled.
  f add command demo_mod --set permission=1
  f add command demo_admin --set permission=3
  f add command demo_owner --set permission=4
  f list
fi
cd "$out"
sh gradlew build --no-daemon --stacktrace
ls build/libs/*.jar
