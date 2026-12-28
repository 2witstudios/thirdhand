#!/bin/bash
# Each app with 1, 6 and 12 windows, opened behind the person's. Only on a hosted Mac.
set -uo pipefail
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || { echo "only on a hosted machine" >&2; exit 2; }
at=$PWD/build/first; work=$HOME/first-work; mkdir -p "$work"
sw_vers; sysctl -n machdep.cpu.brand_string hw.ncpu
echo "| App | Windows | How it came forward | Asked | Times | First answer, ms: median / slowest tenth / slowest | Done after | App activated | Focused window | Main window | Focused control |"
echo "|---|---|---|---|---|---|---|---|---|---|---|"
defaults write -g AppleWindowTabbingMode never; for app in com.apple.TextEdit com.apple.dt.Xcode; do defaults write $app ApplePersistenceIgnoreState -bool true; done
defaults write com.apple.finder FinderSpawnTab -bool false; killall Finder; sleep 3
open -g -n "$at/other.app" --args other 1; sleep 3; other=$(pgrep -nx other)
# The runner takes the picture, since it may, and says so by taking the wish away.
picture() { touch "$work/$1.wanted"; for _ in $(seq 20); do [ -e "$work/$1.wanted" ] || return 0; sleep 0.5; done; echo "no picture of $1"; }
probe() { "$at/first-answer" "$1" "$2" "$3" "$other" || { echo "FAILED: $1 with $3 windows"; bad=1; }; }
# Hosted Macs have no "Xcode.app", only one with its version for each.
bad=0; xcode=$(xcode-select -p); xcode=${xcode%/Contents/Developer}; echo "Xcode: ${xcode##*/}"
for app in ${APPS:-Xcode TextEdit Finder appkit swiftui}; do for n in 1 6 12; do
  echo "$(date +%T) $app $n"
  all=(); for i in $(seq "$n"); do
    f=$work/$app-$n-$i; mkdir -p "$f"
    case $app in
      Xcode) (cd "$f" && swift package init --type executable --name "Small$i" > /dev/null) || exit 1; all+=("$f/Package.swift") ;;
      TextEdit) printf '{\\rtf1\\ansi Some words, number %s.}' "$i" > "$f/text.rtf"; all+=("$f/text.rtf") ;;
      Finder) all+=("$f") ;;
    esac
  done
  case $app in
    Xcode) open -g -a "$xcode" "${all[@]}"; sleep 45; pid=$(pgrep -nx Xcode)
      picture "xcode-$n-asks"; "$at/first-answer" settle "$pid" 0 "$other"; open -g -a "$xcode" "${all[@]}"; sleep 20; "$at/first-answer" settle "$pid" 0 "$other"; picture "xcode-$n-then" ;;
    TextEdit) open -g -a TextEdit "${all[@]}"; sleep 6; pid=$(pgrep -nx TextEdit) ;;
    Finder) open -g "${all[@]}"; sleep 4; pid=$(pgrep -nx Finder) ;;
    *) open -g -n "$at/shows.app" --args $app "$n"; sleep 4; pid=$(pgrep -nx shows) ;;
  esac
  probe "$app" "$pid" "$n"
  # Without its projects the next rounds would show nothing either, and Macs are few.
  [ $app = Xcode ] && [ $bad = 1 ] && exit 1
  if [ $app = Finder ]; then killall Finder; else kill "$pid"; sleep 3; kill -9 "$pid" 2> /dev/null; fi; sleep 3
done; done
exit $bad
