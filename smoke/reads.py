# Every picture of every film, decoded by Media Foundation: reads.py <folder>
import glob, os, shutil, sys
os.environ["OPENCV_VIDEOIO_MSMF_ENABLE_HW_TRANSFORMS"] = "0"  # There is no graphics card.
os.environ["OPENCV_VIDEOIO_DEBUG"] = "1"; os.environ["OPENCV_LOG_LEVEL"] = "DEBUG"
import cv2
from cv2 import videoio_registry as known
print("OpenCV", cv2.__version__, [known.getBackendName(b) for b in known.getStreamBackends()])
for f in sorted(glob.glob(os.path.join(glob.escape(sys.argv[1]), "*.mp4"))):
    shutil.copy(f, "plain.mp4")  # OpenCV takes no other letters in a name.
    film = cv2.VideoCapture(os.path.abspath("plain.mp4"), cv2.CAP_MSMF); n = 0
    assert film.isOpened(), ascii(f)
    while True:
        ok, picture = film.read()
        if not ok: break
        n += 1
        if n == 60: cv2.imwrite(f"out/windows-decoded-{picture.shape[1]}.png", picture)
    film.release(); print(ascii(f"DECODED by Media Foundation: {os.path.basename(f)}, {n} pictures")); assert n > 100
