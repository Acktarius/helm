"""Export the three SVG options. Requires Python 3 and rsvg-convert."""

from pathlib import Path
import struct
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parent
SIZES = (16, 24, 32, 48, 64, 128, 256, 512, 1024)

for name in ("split-h", "navigator", "wayfinder"):
    destination = ROOT / name
    destination.mkdir(exist_ok=True)
    for size in SIZES:
        subprocess.run([
            "rsvg-convert", "--width", str(size), "--height", str(size),
            "--output", str(destination / f"icon-{size}.png"),
            str(ROOT / f"{name}.svg"),
        ], check=True)

    # Windows supports PNG payloads in ICO entries, including the 256px size.
    ico_sizes = (16, 24, 32, 48, 64, 128, 256)
    payloads = [(destination / f"icon-{s}.png").read_bytes() for s in ico_sizes]
    offset = 6 + 16 * len(payloads)
    entries = []
    for size, payload in zip(ico_sizes, payloads):
        entries.append(struct.pack(
            "<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(payload), offset,
        ))
        offset += len(payload)
    (destination / "icon.ico").write_bytes(
        struct.pack("<HHH", 0, 1, len(payloads)) + b"".join(entries + payloads)
    )

    # Modern macOS ICNS chunks use PNG data; include standard and Retina sizes.
    chunks = []
    for tag, size in ((b"icp4", 16), (b"icp5", 32), (b"icp6", 64),
                      (b"ic07", 128), (b"ic08", 256), (b"ic09", 512),
                      (b"ic10", 1024), (b"ic11", 32), (b"ic12", 64),
                      (b"ic13", 256), (b"ic14", 512)):
        payload = (destination / f"icon-{size}.png").read_bytes()
        chunks.append(tag + struct.pack(">I", len(payload) + 8) + payload)
    body = b"".join(chunks)
    (destination / "icon.icns").write_bytes(b"icns" + struct.pack(">I", len(body) + 8) + body)

    with zipfile.ZipFile(ROOT / f"{name}.zip", "w", zipfile.ZIP_DEFLATED) as archive:
        archive.write(ROOT / f"{name}.svg", f"{name}/{name}.svg")
        for asset in sorted(destination.iterdir()):
            archive.write(asset, f"{name}/{asset.name}")
    print(f"Exported {name}: SVG, nine PNG sizes, ICO, ICNS, ZIP")
