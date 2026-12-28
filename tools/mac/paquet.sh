#!/bin/bash
# Provisoire : ce que contient l'application construite.
A=$1
codesign -dv --verbose=4 $A 2>&1 | head -16; spctl -a -vv $A 2>&1; plutil -p $A/Contents/Info.plist; ls -laR $A/Contents | head -40; ls -la out
for a in $(lipo -archs $A/Contents/MacOS/RustPorts); do echo "bibliothèques ($a) :"; otool -arch $a -L $A/Contents/MacOS/RustPorts | tail -n +2 | awk '{print $1}' | xargs -n1 basename | sort -u | tr '\n' ' '; echo; done
