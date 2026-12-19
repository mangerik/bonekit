"""Makes the films in this folder again, which needs ffmpeg with x264 and x265. No test runs it.

A red square crosses a pale ground from left to right and jumps once, 24 pictures in one second. The third film is one
grey picture that is larger than `bonekit look` accepts.
"""

import os
import subprocess

W, H, N = 96, 64, 24


def picture(i):
    """The square begins at x = 4 and goes 3 px further each time. It jumps 28 px high in the middle."""
    x, y = 4 + i * 3, 44 - round(28 * (1 - ((i - 12) / 12) ** 2))
    out = bytearray()
    for row in range(H):
        for column in range(W):
            if x <= column < x + 16 and y <= row < y + 16:
                out += bytes((200, 40, 40))
            else:
                out += bytes((70, 110, 70) if row >= 60 else (225, 230, 235))
    return bytes(out)


def make(name, raw, size, *options):
    begin = ["ffmpeg", "-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", size, "-r", "24", "-i", "-"]
    plain = ["-vf", "scale=out_color_matrix=bt601:out_range=tv", "-fflags", "+bitexact", "-flags:v", "+bitexact"]
    subprocess.run([*begin, *plain, "-map_metadata", "-1", *options, name], input=raw, check=True)


os.chdir(os.path.dirname(os.path.abspath(__file__)))
H264 = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-preset", "slow", "-crf", "20", "-g", "12", "-bf", "2"]
H265 = ["-c:v", "libx265", "-pix_fmt", "yuv420p10le", "-crf", "20", "-tag:v", "hvc1", "-x265-params"]
film = b"".join(picture(i) for i in range(N))
make("square-h264.mp4", film, f"{W}x{H}", *H264)
make("square-h265.mov", film, f"{W}x{H}", *H265, "log-level=error:keyint=12:min-keyint=12:bframes=2:info=0")
make("too-large.mp4", bytes([128]) * (8192 * 1168 * 3), "8192x1168", *H264)
