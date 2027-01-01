"""Prepare a speaker-balanced Mini LibriSpeech dev-clean-2 sample offline."""
import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import re
import subprocess
import tarfile

SHA256 = "176ec501490eced2d6c1f89f4f0ddc7dfe799e649e5322f8ba49fe3ff50c8012"


def prepare(archive, output, per_speaker):
    if per_speaker < 1:
        raise ValueError("Choose at least one recording per speaker")
    with archive.open("rb") as source:
        if hashlib.file_digest(source, "sha256").hexdigest() != SHA256:
            raise ValueError("Expected the original OpenSLR 31 dev-clean-2.tar.gz")
    speakers = defaultdict(dict)
    with tarfile.open(archive) as corpus:
        for item in corpus:
            if item.name.endswith(".trans.txt"):
                for line in corpus.extractfile(item).read().decode().splitlines():
                    key, text = line.split(" ", 1)
                    speakers[key.split("-")[0]][key] = text
    # Stable order independent of tar layout, file system and Python hash seed.
    sample = {}
    for speaker in sorted(speakers):
        items = speakers[speaker]
        for key in sorted(items, key=lambda k: hashlib.sha256(k.encode()).digest())[:per_speaker]:
            sample[key] = items[key]
    output.mkdir(parents=True, exist_ok=True)
    converted = set()
    with tarfile.open(archive) as corpus:
        for item in corpus:
            key = Path(item.name).stem
            if item.name.endswith(".flac") and key in sample and re.fullmatch(r"[0-9-]+", key):
                subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-i", "pipe:0",
                                "-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le",
                                str(output / (key + ".wav"))],
                               input=corpus.extractfile(item).read(), check=True)
                converted.add(key)
    if not sample or converted != sample.keys():
        raise ValueError("Incomplete corpus")
    rows = "".join(f"{key}.wav\t{text}\n" for key, text in sample.items())
    (output / "samples.tsv").write_text(rows, encoding="utf-8")
    print(f"{len(sample)} recordings across {len(speakers)} speakers")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--per-speaker", type=int, default=5)
    args = parser.parse_args()
    prepare(args.archive, args.output, args.per_speaker)
