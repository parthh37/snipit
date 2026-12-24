#!/bin/bash
# Installs a built Snipit on this Mac, uses it like a person would and checks what comes out.
#
#   scripts/macos-smoke/run.sh <Snipit.app or .dmg> <folder for screenshots>
#
# ONLY for a throwaway CI machine: it grants Snipit the Screen Recording and Accessibility
# permissions by editing macOS' privacy database (which takes a machine without System Integrity
# Protection, like GitHub's), replaces Snipit's settings, and takes over the mouse and keyboard.
set -uo pipefail
[ -n "${CI:-}" ] || { echo "This takes over the machine; it only runs in CI."; exit 2; }

package=$1
mkdir -p "$2"
out=$(cd "$2" && pwd)
here=$(cd "$(dirname "$0")" && pwd)
bin=$(mktemp -d)
snips="$HOME/Pictures/Snipit"
config="$HOME/Library/Application Support/com.snipit.app"
failures=0

for name in tool target virtual-display; do
  clang -fobjc-arc -framework AppKit -framework CoreGraphics "$here/$name.m" -o "$bin/$name" || exit 1
done

pass() { echo "ok    $1"; }
fail() {
  echo "FAIL  $1"
  failures=$((failures + 1))
}
# check <what> <command...>
check() {
  local what=$1
  shift
  if "$@"; then pass "$what"; else fail "$what"; fi
}
equal() { [ "$1" = "$2" ] || { echo "      got '$1', wanted '$2'"; return 1; }; }
# within <seconds> <command...>: retries until it succeeds
within() {
  local end=$((SECONDS + $1))
  shift
  until "$@"; do
    [ $SECONDS -lt $end ] || return 1
    sleep 0.2
  done
}
shot() { screencapture -x "$out/$1.png" "$out/$1-retina.png" 2>/dev/null; }
tool() { "$bin/tool" "$@"; }

count() { find "$snips" -name '*.png' 2>/dev/null | wc -l | tr -d ' '; }
newest() { ls -t "$snips"/*.png | head -n1; }
more_than() { [ "$(count)" -gt "$1" ]; }
size() { tool image "$1" | head -n1 | cut -d' ' -f1,2; }

shows_main() { tool windows Snipit | grep -q 'layer=0 .*| Snipit$'; }
hides_main() { ! shows_main; }
shows_overlay() { tool windows Snipit | grep -q 'layer=1000 .*alpha=1 .*Snipit capture$'; }
hides_overlay() { ! shows_overlay; }
running() { pgrep -xq snipit || pgrep -xq Snipit; }

stop_app() {
  pkill -ix snipit
  within 5 eval '! running'
}
# start_app <settings json>
start_app() {
  stop_app
  mkdir -p "$config"
  echo "$1" >"$config/settings.json"
  open -a Snipit --stdout "$out/app.log" --stderr "$out/app.log" --args --minimized
  within 15 running
  sleep 3
}
# Sends arguments to the running app the way a second launch does.
send() { open -n -a Snipit --args "$@"; }
close_main() {
  if shows_main; then
    osascript -e 'tell application "System Events" to tell process "Snipit" to click button 1 of window "Snipit"' >/dev/null 2>&1
    within 3 hides_main
  fi
}
# taken <seconds> <count before>: the new capture's path
taken() { within "$1" more_than "$2" && sleep 0.5 && newest; }

grant() {
  for service in "$@"; do
    sudo sqlite3 "/Library/Application Support/com.apple.TCC/TCC.db" \
      "INSERT OR REPLACE INTO access (service, client, client_type, auth_value, auth_reason, auth_version, flags)
       VALUES ('$service', 'com.snipit.app', 0, 2, 4, 1, 0)"
  done
  sudo pkill -x tccd
  sleep 1
}
# macOS 15 and later also ask, now and then, whether a program with the permission may go on
# recording the screen.
allow_recording() {
  local prompt
  prompt=$(tool windows | grep -E '260x[0-9]+ .*UserNotificationCenter' | head -n1)
  [ -n "$prompt" ] || return 0
  echo "      macOS asks: $prompt"
  read -r x y h < <(echo "$prompt" | sed -E 's/.*layer=[0-9-]+ ([0-9.-]+),([0-9.-]+) 260x([0-9]+).*/\1 \2 \3/')
  tool click $((x + 130)) $((y + h - 64))
  sleep 1
}

# A crash fails the test below; its dialog would only get in the way.
defaults write com.apple.CrashReporter DialogType none

echo "== Install"
case $package in
*.dmg)
  hdiutil attach -nobrowse -mountpoint /tmp/snipit-dmg "$package" >/dev/null
  ls -la /tmp/snipit-dmg
  check "the disk image links to Applications" test -L /tmp/snipit-dmg/Applications
  cp -R /tmp/snipit-dmg/Snipit.app /Applications/
  hdiutil detach /tmp/snipit-dmg >/dev/null
  ;;
*) cp -R "$package" /Applications/ ;;
esac
check "the signature is intact" codesign --verify --deep --strict /Applications/Snipit.app
lipo -archs /Applications/Snipit.app/Contents/MacOS/* || true
codesign -dv /Applications/Snipit.app 2>&1 | grep -E 'Identifier|Signature|flags'

"$bin/virtual-display" 1280 800 &
display=$!
sleep 4
tool displays
read -r _ rx ry rw _ rs < <(tool displays | sed -n 2p)
check "the second monitor is a Retina one" equal "${rs:-none}" 2

"$bin/target" 200 150 700 500 &
"$bin/target" $((rx + 100)) $((ry + 100)) 600 400 &
sleep 2

echo "== Without permission"
start_app '{"afterCapture":"save","autostartInitialized":true,"trayHintShown":true}'
before=$(count)
send --capture-fullscreen
check "says what is missing in the main window" within 5 shows_main
sleep 2
shot 01-no-permission
check "takes no picture" equal "$(count)" "$before"
tool windows | grep -v 'layer=-'
pkill -x UserNotificationCenter
pkill -x universalAccessAuthWarn
grant kTCCServiceScreenCapture

echo "== Full screen"
start_app '{"afterCapture":"save","autostartInitialized":true,"trayHintShown":true}'
shot 02-idle
tool windows Snipit
tool move 100 900
before=$(count)
send --capture-fullscreen
file=$(taken 10 "$before")
check "captures the monitor under the pointer" test -n "$file"
cp "$file" "$out/03-fullscreen.png"
main=$(tool displays | head -n1 | cut -d' ' -f4,5)
check "at its full size" equal "$(size "$file")" "$main"
check "with the windows on it" tool rows "$file" 250 40
echo "      $(basename "$file")"
sleep 1
allow_recording
check "macOS has no more questions" eval '! tool windows | grep -q UserNotificationCenter'

tool move $((rx + 30)) $((ry + 700))
before=$(count)
send --capture-fullscreen
file=$(taken 10 "$before")
cp "$file" "$out/04-fullscreen-retina.png"
check "captures the Retina monitor in all its pixels" equal "$(size "$file")" "2560 1600"
check "with the windows on it" tool rows "$file" 300 80

echo "== Region"
before=$(count)
tool move 1000 700
tool click 700 160 # the title bar, to make the target the active program
sleep 1
# With its shortcut: starting a second Snipit to tell the first would change the active program.
tool key 21 cmd shift alt
check "the shortcut opens the overlay" within 10 shows_overlay
tool windows Snipit
front=$(tool front)
check "without taking over from the active program" equal "$front" target
sleep 0.5
tool move 400 400
sleep 0.5
shot 05-overlay
(tool drag 220 200 620 500 1500 &)
sleep 1.6
shot 06-overlay-drag
file=$(taken 10 "$before")
check "a dragged region has its size" equal "$(size "$file")" "401 301"
check "and its contents" tool rows "$file" 5 40
cp "$file" "$out/07-region.png"
check "the overlays close" within 5 hides_overlay

before=$(count)
send --capture
within 10 shows_overlay
sleep 0.5
tool drag $((rx + 120)) $((ry + 150)) $((rx + 420)) $((ry + 350))
file=$(taken 10 "$before")
check "on the Retina monitor it has twice the pixels" equal "$(size "$file")" "601 401"
check "and its contents" tool rows "$file" 10 80
cp "$file" "$out/08-region-retina.png"

before=$(count)
send --capture-repeat
file=$(taken 10 "$before")
check "repeating it takes a picture" test -n "$file"
check "of the same area" cmp -s <(tool image "$file" 10 10 10 200) <(tool image "$out/08-region-retina.png" 10 10 10 200)

before=$(count)
send --capture
within 10 shows_overlay
sleep 0.5
tool click 500 400
file=$(taken 10 "$before")
check "clicking a window captures just that" equal "$(size "$file")" "700 500"
cp "$file" "$out/09-window.png"
grep -A8 "$(basename "$file" .png)" "$config"/*.json | head -20

before=$(count)
send --capture
within 10 shows_overlay
tool key 53
check "Esc closes the overlays" within 5 hides_overlay
check "and takes no picture" equal "$(count)" "$before"

echo "== Scrolling"
before=$(count)
send --capture-scrolling
sleep 3
shot 10-no-accessibility
check "asks for Accessibility first" shows_main
pkill -x universalAccessAuthWarn
close_main
grant kTCCServiceAccessibility
start_app '{"afterCapture":"save","autostartInitialized":true,"trayHintShown":true}'
for monitor in "main 220 200 800 640 30 40" "retina $((rx + 120)) $((ry + 160)) $((rx + 420)) $((ry + 490)) 60 80"; do
  read -r name x1 y1 x2 y2 column row <<<"$monitor"
  before=$(count)
  send --capture-scrolling
  within 10 shows_overlay
  sleep 0.5
  tool drag "$x1" "$y1" "$x2" "$y2"
  sleep 3
  shot "11-scrolling-$name"
  file=$(taken 90 "$before")
  cp "$file" "$out/12-scrolled-$name.png"
  size "$file"
  check "scrolls through the whole view ($name)" tool rows "$file" "$column" "$row"
  check "to the end ($name)" equal "$(tool rows "$file" "$column" "$row" | tail -n1)" "rows 0 to 99"
done

echo "== Countdown and pointer"
start_app '{"afterCapture":"save","captureDelay":3,"captureCursor":true,"autostartInitialized":true,"trayHintShown":true}'
tool move 210 300
before=$(count)
send --capture-fullscreen
sleep 2
shot 13-countdown
file=$(taken 10 "$before")
cp "$file" "$out/14-pointer.png"
main_size=$(size "$file")
check "captures after the countdown" equal "$main_size" "$main"

echo "== Editor"
start_app '{"afterCapture":"edit","autostartInitialized":true,"trayHintShown":true}'
before=$(count)
send --capture
within 10 shows_overlay
sleep 0.5
tool drag 220 200 820 600
file=$(taken 10 "$before")
check "opens the capture in the editor" within 5 shows_main
sleep 3
shot 15-editor
check "Snipit is the active program then" equal "$(tool front)" Snipit
cp "$file" "$out/15-before-edit.png"
before=$(count)
tool key 0 # A, the arrow tool
sleep 0.5
tool drag 650 420 1000 580
sleep 1
shot 15-editor-arrow
tool key 1 cmd # save
# The drag's middle, in the picture: it is shown at 89%, from 561,318 on the screen.
arrow_saved() { tool image "$file" 296 204 | tail -n1 | awk '{ exit !($1 > 180 && $2 < 90 && $3 < 90) }'; }
# Well under the 10 seconds after which the editor stops waiting for its PNG worker.
check "an arrow drawn on it is saved" within 5 arrow_saved
tool image "$file" 296 204
check "in the same picture, at its full size" equal "$(size "$file")" "601 401"
check "and not as a second one" equal "$(count)" "$before"
check "with a project to edit it again" test -s "${file%.png}.snip"
cp "$file" "$out/15-edited.png"
shot 15-editor-saved

echo "== Main window"
start_app '{"afterCapture":"save","autostartInitialized":true,"trayHintShown":true}'
open -a Snipit
check "opening Snipit again shows its window" within 5 shows_main
sleep 2
shot 16-main
close_main
check "closing the window hides it" hides_main
check "and Snipit keeps running" running
open -a Snipit
check "the Dock icon brings it back" within 5 shows_main
close_main

echo "== Widget"
read -r wx wy < <(tool windows Snipit | sed -n 's/.*layer=3 \([0-9.-]*\),\([0-9.-]*\) .*/\1 \2/p')
echo "      widget at $wx,$wy"
tool move $((wx + 32)) $((wy + 8))
sleep 2
shot 17-widget
tool windows Snipit
check "it opens under the pointer" eval "tool windows Snipit | grep -q 'layer=3 .* 224x112'"
before=$(count)
tool click $((wx + 32)) $((wy + 42))
check "its button starts a capture" within 10 shows_overlay
tool key 53
within 5 hides_overlay

echo "== Full-screen program"
"$bin/target" 300 200 600 400 fullscreen &
sleep 6
tool move 960 540
before=$(count)
send --capture
check "the overlay covers another program's full screen" within 10 shows_overlay
sleep 1
shot 18-full-screen-overlay
tool drag 100 300 500 600
file=$(taken 10 "$before")
cp "$file" "$out/19-full-screen-region.png"
check "and captures from it" tool rows "$file" 395 40

echo "== Quit"
osascript -e 'quit app "Snipit"'
check "quits" within 5 eval '! running'

echo
cat "$out/app.log"
ls -la "$snips"
ls ~/Library/Logs/DiagnosticReports 2>/dev/null | grep -i snipit && fail "it crashed"
kill "$display"
pkill -x target
echo "$failures failed"
[ "$failures" -eq 0 ]
