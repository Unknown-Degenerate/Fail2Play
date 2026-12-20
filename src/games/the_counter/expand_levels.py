"""Append three original themed packs to the immutable v0.9.0 catalog.

Run after generate_levels.py to reproduce the entire catalog. Re-running
this script alone also reproduces the extension without changing old IDs.
No upstream layouts are read or downloaded.
"""
import random
from generate_levels import ROOT, generate, verify

BASE_COUNT = 254
PACKS = (("Compact", 50), ("Warehouse", 100), ("Challenge", 70))


def signature(rows):
    # Ignore the player marker (but retain its target, if any).
    grid = tuple(row.replace("@", ".").replace("+", "o") for row in rows)
    # Normalize rotations and reflections, including rectangular layouts.
    variants = []
    for _ in range(4):
        variants.extend((grid, tuple(row[::-1] for row in grid)))
        grid = tuple("".join(col[::-1]) for col in zip(*grid))
    return min(variants)


def main():
    levels = [b.splitlines() for b in (ROOT / "levels.txt").read_text().strip().split("\n\n")][:BASE_COUNT]
    solutions = (ROOT / "levels.solutions").read_text().splitlines()[:BASE_COUNT]
    assert len(levels) == len(solutions) == BASE_COUNT
    used = {tuple(rows) for rows in levels}
    signatures = {signature(rows) for rows in levels}
    assert len(signatures) == BASE_COUNT, "duplicate legacy layout"
    rng = random.Random(0xC017E2026)
    for pack, size in PACKS:
        for i in range(size):
            band = i // 10
            if pack == "Compact":
                config = (8 + band + i % 2, 7 + band // 2, 2 + band, 9 + band * 4 + i % 3, 3 + band * 2)
            elif pack == "Warehouse":
                config = (10 + band + i % 3, 8 + band // 2, 2 + band, 12 + band * 4 + i % 4, 7 + band * 2)
            else:
                config = (9 + band + i % 3, 8 + band // 2 + i % 2, 2 + band, 13 + band * 5 + i % 5, 8 + band * 3)
            for _ in range(100):
                rows, solution = generate(rng, *config, used)
                sig = signature(rows)
                if sig not in signatures:
                    signatures.add(sig)
                    levels.append(rows)
                    solutions.append(solution)
                    break
            else:
                raise RuntimeError(f"could not generate unique {pack} puzzle {i+1}")
        print(f"{pack}: {size} original puzzles")
    assert len(levels) == len(solutions) == len(signatures) == BASE_COUNT + sum(n for _, n in PACKS)
    pushes = [verify(rows, solution) for rows, solution in zip(levels, solutions)]
    (ROOT / "levels.txt").write_text("\n\n".join("\n".join(rows) for rows in levels) + "\n")
    (ROOT / "levels.solutions").write_text("\n".join(solutions) + "\n")
    print(f"{len(levels)} unique layouts under rotations/reflections; verified witnesses, {min(pushes)}–{max(pushes)} pushes")


if __name__ == "__main__":
    main()
