#!/bin/bash
# Wine smoke test: launch, click every tab, screenshot each, grep for access violations.
source /tmp/wenv.sh
export WINEDEBUG=warn+seh
EXE=/tmp/target/x86_64-pc-windows-gnullvm/release/boostopia.exe
OUT=/tmp/shots; rm -rf $OUT; mkdir -p $OUT
pgrep Xvfb >/dev/null || (Xvfb :9 -screen 0 1280x800x24 >/dev/null 2>&1 &) ; sleep 2
wineserver -k 2>/dev/null; sleep 1
# first launch shows the welcome guide
wine $EXE > /tmp/wine.log 2>&1 &
sleep 12
WID=$(xdotool search --name '^Boostopia$' | head -1)
echo "window: $WID"
xdotool windowactivate $WID 2>/dev/null; sleep 1
import -window $WID $OUT/00-welcome.png
names=(home games blackbox clean tweaks startup crashes system safety options style)
for i in $(seq 0 10); do
  # keyboard nav: 1..9, 0 = Options; Style via sidebar click
  if [ $i -lt 9 ]; then xdotool key --window $WID $((i+1)); elif [ $i -eq 9 ]; then xdotool key --window $WID 0; else
    eval $(xdotool getwindowgeometry --shell $WID); xdotool mousemove --window $WID 80 $((92+12+10*38+16)) click 1; fi
  sleep 3
  [ $i -eq 6 ] && { eval $(xdotool getwindowgeometry --shell $WID); xdotool mousemove --window $WID 270 120 click 1; sleep 6; }
  import -window $WID $OUT/$(printf %02d $((i+1)))-${names[$i]}.png
  # scroll down and capture the lower half too for long pages
  xdotool mousemove --window $WID 500 400; for k in 1 2 3 4 5 6; do xdotool click 5; done; sleep 1
  import -window $WID $OUT/$(printf %02d $((i+1)))-${names[$i]}-scrolled.png
done
pgrep -f boostopia.exe >/dev/null && echo "STILL RUNNING: yes" || echo "STILL RUNNING: NO"
wineserver -k; sleep 1
echo "c0000005 count: $(grep -c c0000005 /tmp/wine.log)"
grep -i "panic\|err:" /tmp/wine.log | sort | uniq -c | sort -rn | head -15
ls $OUT
