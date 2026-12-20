"""Check the Rust source's piece geometry without requiring a Rust compiler."""
import pathlib
import re
import unittest

SOURCE = (pathlib.Path(__file__).resolve().parents[1] / "src/games/block_tarpit/mod.rs").read_text()
BLOCK = SOURCE.split("const SHAPES: [[Cell; 4]; 7] = [", 1)[1].split("];", 1)[0]
SHAPES = {}
for line in BLOCK.splitlines():
    found = re.search(r"\[(.*?)\],\s*//\s*([IJLOSTZ])\s*$", line)
    if found:
        SHAPES[found.group(2)] = [(int(x),int(y)) for x,y in re.findall(r"\((\d+),(\d+)\)",found.group(1))]

def normalize(cells):
    min_x = min(x for x,y in cells)
    min_y = min(y for x,y in cells)
    return tuple(sorted((x-min_x,y-min_y) for x,y in cells))

def canonical(cells):
    rotations=[]
    for _ in range(4):
        rotations.append(normalize(cells))
        cells=[(-y,x) for x,y in cells]
    return min(rotations)

class GeometryTest(unittest.TestCase):
    def test_seven_distinct_tetrominoes(self):
        self.assertEqual(set(SHAPES), set("IJLOSTZ"))
        classes=set()
        for name, cells in SHAPES.items():
            self.assertEqual(len(set(cells)),4, name)
            reached=set()
            queue=[cells[0]]
            while queue:
                x,y=queue.pop()
                if (x,y) in reached:
                    continue
                reached.add((x,y))
                for neighbor in [(x-1,y),(x+1,y),(x,y-1),(x,y+1)]:
                    if neighbor in cells:
                        queue.append(neighbor)
            self.assertEqual(len(reached),4,name)
            classes.add(canonical(cells))
        self.assertEqual(len(classes),7)

if __name__ == "__main__":
    unittest.main()
