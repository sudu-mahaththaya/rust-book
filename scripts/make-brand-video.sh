#!/usr/bin/env bash
# Build docs/rustbook-brand-video.mp4 — RustBook commercial brand video.
#
# 22.5s, 1280x720: brand opener -> library -> reader -> settings -> outro,
# built from the real app screenshots (docs/shot-*.png) with the bundled
# brand fonts and an original synthesized ambient-pad soundtrack.
# Requires: ffmpeg (libx264, libfreetype drawtext), python3 not needed.
# Re-run after refreshing screenshots:  bash scripts/make-brand-video.sh
set -euo pipefail
cd "$(dirname "$0")/.."

W=1280; H=720; FPS=30
OUT="docs/rustbook-brand-video.mp4"
TMP="$(mktemp -d)"; trap 'rm -rf "$TMP"' EXIT
ALBERT="$PWD/assets/fonts/AlbertSans.ttf"
INTER="$PWD/assets/fonts/InterTight.ttf"
MONO="$PWD/assets/fonts/SplineSansMono.ttf"
EMBER="#f36149"; PEACH="#ffb4a6"; AMBER="#ffb95f"; DIM="#bca8a0"; BG="#141219"

# --- glow sprites (radial falloff, blurred) ---------------------------------
ffmpeg -y -v error -f lavfi -i "color=c=#f36149:s=900x900:d=0.04" \
  -vf "format=rgba,geq=r='243':g='97':b='73':a='clip(255*pow(max(0,1-hypot(X-450,Y-450)/450),2.0),0,255)',gblur=sigma=40" \
  -frames:v 1 -update 1 "$TMP/glow-ember.png"
ffmpeg -y -v error -f lavfi -i "color=c=#6040be:s=900x900:d=0.04" \
  -vf "format=rgba,geq=r='96':g='64':b='190':a='clip(255*pow(max(0,1-hypot(X-450,Y-450)/450),2.0),0,255)',gblur=sigma=40" \
  -frames:v 1 -update 1 "$TMP/glow-violet.png"

txt() { printf '%s' "$2" > "$TMP/$1.txt"; }   # drawtext textfiles avoid filter escaping
txt tagline   "READ AT THE SPEED OF FOCUS"
txt tagline2  "Every Rust book. Offline. With a voice that reads along."
txt name      "RustBook"
txt free      "Free & open source — MIT OR Apache-2.0"
txt url       "github.com/sudu-mahaththaya/rust-book"
txt install   "curl -fsSL https://raw.githubusercontent.com/sudu-mahaththaya/rust-book/main/install-curl.sh | bash"
txt logo      "R"
txt s2eye     "01 — THE LIBRARY"
txt s2title   "Every Rust book. Offline."
txt s2sub     "23 books · 1,600+ chapters · rustdoc linked live from your toolchain"
txt s3eye     "02 — FOCUS READING"
txt s3title   "Read at the speed of focus"
txt s3sub     "One lit word · a human offline voice · eyes never lose the line"
txt s4eye     "03 — MAKE IT YOURS"
txt s4title   "Designed around you"
txt s4sub     "Themes · highlight styles · Reduce Motion · undoable everything"

FADEIN="alpha='if(lt(t,1.4),max(0,(t-0.25)/0.9),1)'"

# --- scene 1: brand opener (3.5s) --------------------------------------------
ffmpeg -y -v error \
  -f lavfi -i "color=c=$BG:s=${W}x720:d=3.5:r=$FPS" \
  -loop 1 -t 3.5 -i "$TMP/glow-ember.png" -loop 1 -t 3.5 -i "$TMP/glow-violet.png" \
  -filter_complex "[0][1]overlay=760:-260:format=auto:shortest=1[e];[e][2]overlay=-280:340:format=auto:shortest=1[g];
    [g]drawtext=fontfile='$ALBERT':textfile='$TMP/logo.txt':fontsize=88:fontcolor=#3d0200:box=1:boxcolor=$EMBER:boxborderw=34:x='(w-text_w)/2':y=118:$FADEIN,
    drawtext=fontfile='$ALBERT':textfile='$TMP/name.txt':fontsize=96:fontcolor=white:x='(w-text_w)/2':y=272:$FADEIN,
    drawtext=fontfile='$INTER':textfile='$TMP/tagline.txt':fontsize=27:fontcolor=$PEACH:x='(w-text_w)/2':y=412:$FADEIN,
    drawtext=fontfile='$INTER':textfile='$TMP/tagline2.txt':fontsize=24:fontcolor=$DIM:x='(w-text_w)/2':y=464:$FADEIN,
    fade=t=in:st=0:d=0.7,fade=t=out:st=2.9:d=0.6,format=yuv420p[v]" \
  -map "[v]" -c:v libx264 -preset medium -crf 20 -r $FPS "$TMP/s1.mp4"

# --- screenshot scenes with slow Ken-Burns zoom + lower-third caption -------
shot_scene() { # shot_scene out.png dur eye title sub
  local img=$1 dur=$2 eye=$3 title=$4 sub=$5
  local frames=$(python3 -c "print(int($2 * $FPS))")
  # Portrait screenshots fit by height on a branded canvas (never cover-cropped);
  # a gentle zoompan on the still adds life without hiding the UI.
  ffmpeg -y -v error \
    -f lavfi -i "color=c=$BG:s=${W}x720:d=$dur:r=$FPS" \
    -i "$img" \
    -loop 1 -t $dur -i "$TMP/glow-ember.png" -loop 1 -t $dur -i "$TMP/glow-violet.png" \
    -filter_complex "[1]scale=781:720,zoompan=z='1+0.05*on/$frames':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d=$frames:s=781x720:fps=$FPS[shot];
      [0][2]overlay=820:-300:format=auto:shortest=1[e];[e][3]overlay=-320:380:format=auto:shortest=1[g];
      [g][shot]overlay=250:0:format=auto:shortest=1,
      drawbox=x=0:y=ih-158:w=iw:h=158:color=black@0.88:t=fill,
      drawbox=x=0:y=ih-158:w=iw:h=4:color=$EMBER:t=fill,
      drawtext=fontfile='$MONO':textfile='$TMP/$eye.txt':fontsize=20:fontcolor=$AMBER:x=48:y=h-132,
      drawtext=fontfile='$ALBERT':textfile='$TMP/$title.txt':fontsize=42:fontcolor=white:x=48:y=h-104,
      drawtext=fontfile='$INTER':textfile='$TMP/$sub.txt':fontsize=24:fontcolor=$DIM:x=48:y=h-52,
      fade=t=in:st=0:d=0.6,fade=t=out:st=$(python3 -c "print($2-0.6)"):d=0.6,format=yuv420p[v]" \
    -map "[v]" -c:v libx264 -preset medium -crf 20 -r $FPS "$TMP/$eye.mp4"
}
shot_scene docs/shot-home.png     5   s2eye s2title s2sub
shot_scene docs/shot-read.png     5.5 s3eye s3title s3sub
shot_scene docs/shot-settings.png 4.5 s4eye s4title s4sub

# --- scene 5: outro (4s) ------------------------------------------------------
ffmpeg -y -v error \
  -f lavfi -i "color=c=$BG:s=${W}x720:d=4:r=$FPS" \
  -loop 1 -t 4 -i "$TMP/glow-ember.png" -loop 1 -t 4 -i "$TMP/glow-violet.png" \
  -filter_complex "[0][1]overlay=760:-260:format=auto:shortest=1[e];[e][2]overlay=-280:340:format=auto:shortest=1[g];
    [g]drawtext=fontfile='$ALBERT':textfile='$TMP/logo.txt':fontsize=72:fontcolor=#3d0200:box=1:boxcolor=$EMBER:boxborderw=28:x='(w-text_w)/2':y=104:$FADEIN,
    drawtext=fontfile='$ALBERT':textfile='$TMP/name.txt':fontsize=80:fontcolor=white:x='(w-text_w)/2':y=238:$FADEIN,
    drawtext=fontfile='$INTER':textfile='$TMP/free.txt':fontsize=26:fontcolor=$PEACH:x='(w-text_w)/2':y=362:$FADEIN,
    drawtext=fontfile='$MONO':textfile='$TMP/install.txt':fontsize=18:fontcolor=$DIM:x='(w-text_w)/2':y=424:$FADEIN,
    drawtext=fontfile='$ALBERT':textfile='$TMP/url.txt':fontsize=30:fontcolor=$AMBER:x='(w-text_w)/2':y=478:$FADEIN,
    fade=t=in:st=0:d=0.6,fade=t=out:st=3.2:d=0.8,format=yuv420p[v]" \
  -map "[v]" -c:v libx264 -preset medium -crf 20 -r $FPS "$TMP/s5.mp4"

# --- original ambient pad soundtrack (synthesized sine chords) ---------------
pad() { # pad out.wav dur freq...
  local out=$1 dur=$2; shift 2
  local inputs=() filt="" join=""; local i=0
  for f in "$@"; do
    inputs+=(-f lavfi -i "sine=frequency=$f:sample_rate=44100:d=$dur")
    join="${join}[$i:a]"; i=$((i+1))
  done
  filt="${join}amix=inputs=$i:normalize=0,volume=0.11,afade=t=in:st=0:d=0.8,afade=t=out:st=$(python3 -c "print($dur-1.0)"):d=1.0[a]"
  ffmpeg -y -v error "${inputs[@]}" -filter_complex "$filt" -map "[a]" -ar 44100 "$out"
}
pad "$TMP/p1.wav" 3.5 110 130.81 164.81 196.00 246.94   # Am9
pad "$TMP/p2.wav" 5   87.31 130.81 164.81 196.00 220.00 # Fmaj9
pad "$TMP/p3.wav" 5.5 98.00 130.81 164.81 196.00 293.66 # Cmaj9 (G bass)
pad "$TMP/p4.wav" 4.5 146.83 174.61 220.00 261.63 329.63 # Dm9
pad "$TMP/p5.wav" 4   110 130.81 164.81 196.00 246.94   # Am9 return
printf "file '%s/p1.wav'\nfile '%s/p2.wav'\nfile '%s/p3.wav'\nfile '%s/p4.wav'\nfile '%s/p5.wav'\n" "$TMP" "$TMP" "$TMP" "$TMP" "$TMP" > "$TMP/pads.txt"
ffmpeg -y -v error -f concat -safe 0 -i "$TMP/pads.txt" -ar 44100 "$TMP/soundtrack.wav"

# --- concat + mux --------------------------------------------------------------
printf "file '%s/s1.mp4'\nfile '%s/s2eye.mp4'\nfile '%s/s3eye.mp4'\nfile '%s/s4eye.mp4'\nfile '%s/s5.mp4'\n" "$TMP" "$TMP" "$TMP" "$TMP" "$TMP" > "$TMP/scenes.txt"
ffmpeg -y -v error -f concat -safe 0 -i "$TMP/scenes.txt" -i "$TMP/soundtrack.wav" \
  -map 0:v -map 1:a -c:v copy -c:a aac -b:a 128k \
  -af "afade=t=out:st=21:d=1.5" -movflags +faststart "$OUT"
echo "✅ $OUT"
ffprobe -v error -show_entries format=duration,size -show_entries stream=codec_name,width,height -of default=noprint_wrappers=1 "$OUT"
