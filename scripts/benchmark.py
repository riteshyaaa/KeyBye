"""Offline KeyBye benchmark. Input rows: WAV path, reference text (tab separated)."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import time
import unicodedata
import wave


def normalize(text):
    text = unicodedata.normalize("NFC", text.casefold())
    clean = "".join(" " if unicodedata.category(c).startswith("P") else c for c in text)
    return " ".join(clean.split())


def distance(reference, hypothesis):
    previous = list(range(len(hypothesis) + 1))
    for i, left in enumerate(reference, 1):
        row = [i]
        for j, right in enumerate(hypothesis, 1):
            row.append(min(previous[j] + 1, row[-1] + 1, previous[j - 1] + (left != right)))
        previous = row
    return previous[-1]


def rate(errors, total):
    return f"{errors}/{total} ({errors / total:.2%})" if total else f"n/a ({errors} insertions)"


def score(references, transcripts):
    word_errors = words = char_errors = chars = silent = false_speech = 0
    per_recording = []
    for reference, text in zip(references, transcripts, strict=True):
        expected, actual = normalize(reference), normalize(text)
        errors = distance(expected.split(), actual.split())
        per_recording.append(errors)
        if not expected:
            silent += 1
            false_speech += bool(actual)
        else:
            word_errors += errors
            words += len(expected.split())
            left, right = expected.replace(" ", ""), actual.replace(" ", "")
            char_errors += distance(left, right)
            chars += len(left)
    print(f"WER {rate(word_errors, words)} | CER {rate(char_errors, chars)}")
    if silent:
        print(f"False speech on silence: {false_speech}/{silent}")
    return per_recording


def compare(cli, references, transcripts):
    # One persistent model instance, no transcript files or command line text.
    start = time.perf_counter()
    result = subprocess.run([str(cli.resolve()), "correct", "en"],
                            input="".join(t + "\n" for t in transcripts),
                            capture_output=True, text=True, encoding="utf-8")
    elapsed = time.perf_counter() - start
    if result.returncode:
        raise RuntimeError(f"Grammar failed: {result.stderr.strip()}")
    corrected = result.stdout.splitlines()
    if len(corrected) != len(transcripts):
        raise ValueError("Unexpected number of correction results")
    print("Raw TinyASR")
    before = score(references, transcripts)
    print(f"With neural grammar ({elapsed:.2f}s including one model load)")
    after = score(references, corrected)
    changed = sum(a != b for a, b in zip(transcripts, corrected))
    helped = sum(a > b for a, b in zip(before, after))
    hurt = sum(a < b for a, b in zip(before, after))
    print(f"Edited {changed} recordings | fewer word errors {helped} | "
          f"more word errors {hurt} | edits with equal error count {changed - helped - hurt}")


def benchmark(args):
    env = dict(os.environ, KEYBYE_PREVIEW="0")
    if args.compare_grammar:
        if args.language != "en":
            raise ValueError("Neural comparison supports English only")
        for setting in ("TERMS", "REPLACEMENTS", "CLEAN", "CONTEXTUAL", "DEVELOPER",
                        "SPELLING", "GRAMMAR", "DENOISE"):
            env.pop("KEYBYE_" + setting, None)
    references, transcripts = [], []
    seconds = elapsed = 0.0
    count = 0
    for number, row in enumerate(args.manifest.read_text(encoding="utf-8-sig").splitlines(), 1):
        if not row.strip():
            continue
        filename, separator, reference = row.partition("\t")
        if not separator or not filename or "\t" in reference:
            raise ValueError(f"Row {number} must contain a WAV path and one tab before the reference")
        path = args.manifest.parent / filename
        with wave.open(str(path), "rb") as reader:
            duration = reader.getnframes() / reader.getframerate()
        if not duration:
            raise ValueError(f"Empty recording on row {number}")
        start = time.perf_counter()
        result = subprocess.run([str(args.cli.resolve()), "wav", args.language, str(path)],
                                env=env, capture_output=True, text=True, encoding="utf-8")
        elapsed += time.perf_counter() - start
        if result.returncode:
            raise RuntimeError(f"Transcription failed on row {number}: {result.stderr.strip()}")
        references.append(reference)
        transcripts.append(" ".join(result.stdout.splitlines()))
        seconds += duration
        count += 1
    if not count:
        raise ValueError("No examples")
    print(f"{count} files, {seconds:.2f}s audio, {elapsed:.2f}s wall time, "
          f"end-to-end RTF {elapsed / seconds:.3f}")
    if args.compare_grammar:
        compare(args.cli, references, transcripts)
    else:
        score(references, transcripts)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("language")
    parser.add_argument("manifest", type=Path)
    parser.add_argument("--compare-grammar", action="store_true",
                        help="Compare raw English output and offline neural edits on identical hypotheses")
    parser.add_argument("--cli", type=Path, default=Path("target/release/keybye.exe" if os.name == "nt" else "target/release/keybye"))
    try:
        benchmark(parser.parse_args())
    except (OSError, ValueError, RuntimeError, wave.Error, EOFError) as error:
        sys.exit(str(error) or "Invalid WAV file")
