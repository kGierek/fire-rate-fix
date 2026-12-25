#!/bin/sh
# Builds the made-up game and runs the mod in it: run.sh <FireRateFix.dll> [case]
# Cases: 20 the timer as the game has it; 22 the same, but the game loads first; 23 only the message about an
# update (build with --features local,update-test, and have a
# server on port 8765 that answers); 24 the weapon forgets its time
# between two shots at the first; 25 a pistol, clicked 5.6 times a second;
# 26 what a frame costs; 6 another build of the game. OFF=1: with Enabled = 0.
set -e
here=$(cd "$(dirname "$0")" && pwd)
out=$(mktemp -d)
x86_64-w64-mingw32-gcc -O1 -Wall -shared -o "$out/ViceHook.dll" "$here/hook.c"
x86_64-w64-mingw32-gcc -O1 -Wall -o "$out/mock.exe" "$here/mock.c"
cp "$1" "$out/FireRateFix.asi"
[ -z "$OFF" ] || printf '[FireRateFix]\r\nEnabled = 0\r\n' > "$out/FireRateFix.ini"
cd "$out"
${WINE:-wine} mock.exe FireRateFix.asi "${2:-20}" || echo "exit code $?"
cut -c12- FireRateFix.log
ls -l "$out" | tail -n +2
