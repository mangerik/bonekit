#!/bin/bash
# Opens every film with GStreamer, what Ubuntu's own player uses.
for f in "$1"/*.mp4; do
	u="file://$(python3 -c 'import sys,urllib.parse,os;print(urllib.parse.quote(os.path.abspath(sys.argv[1])))' "$f")"
	gst-discoverer-1.0 -v "$u" | grep -i "duration\|width\|height\|frame rate\|colorimetry\|video" | tr -s ' \n' ' '; echo
	n=$(gst-launch-1.0 -v uridecodebin uri="$u" ! fakesink silent=false sync=false 2>&1 | grep -c "chain "); echo "PLAYS on Ubuntu: $(basename "$f"), $n pictures"
	ffprobe -v error -show_entries stream=codec_name,profile,width,height,color_range,color_space,color_primaries,color_transfer,nb_frames,duration -of csv "$f"
done
