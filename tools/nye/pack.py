"""Convert Alice's two year-free masters to seekable Trippin media. No loop crossfade."""
import io
from pathlib import Path
import shutil
import struct
import subprocess
import sys

from PIL import Image

def pack(folder, portrait):
    stem = folder / ("NYE-Alice-Portrait" if portrait else "NYE-Alice-Landscape")
    ff = shutil.which("ffmpeg")
    if not ff:
        import imageio_ffmpeg
        ff = imageio_ffmpeg.get_ffmpeg_exe()
    filters = ("transpose=clock," if portrait else "") + "scale=1280:720:flags=lanczos,fps=60"
    cmd = [ff, "-v", "error", "-i", str(stem.with_suffix(".mp4")), "-vf", filters,
           "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    with subprocess.Popen(cmd, stdout=subprocess.PIPE) as p, stem.with_suffix(".tmp").open("wb") as out:
        out.write(struct.pack("<4sIIIIf", b"TVID", 1, 1280, 720, 1200, 60))
        out.seek(1200 * 8, io.SEEK_CUR)
        index = []
        for i in range(1200):
            data = p.stdout.read(1280 * 720 * 3)
            frame = Image.frombytes("RGB", (1280, 720), data)
            start = out.tell()
            frame.save(out, "JPEG", quality=91, subsampling=0)
            index.append((start, out.tell() - start))
        if p.stdout.read() or p.wait():
            raise ValueError("Expected exactly 20 seconds at 60 fps")
        out.seek(24)
        for entry in index:
            out.write(struct.pack("<II", *entry))
    stem.with_suffix(".tmp").replace(stem.with_suffix(".tvid"))

if __name__ == "__main__":
    for vertical in (False, True):
        pack(Path(sys.argv[1]), vertical)
