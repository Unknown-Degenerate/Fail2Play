"""Generate original solvable crate-pushing levels, without imported level data.

The reverse builder starts with crates on goals and walks/pulls crates.
Inverting the recorded legal reverse steps produces a complete forward solution.
This is a build-time authoring tool, not a game runtime dependency.
"""
from collections import deque
from pathlib import Path
import random

ROOT=Path(__file__).resolve().parent
DIRS={"w":(0,-1),"a":(-1,0),"s":(0,1),"d":(1,0)}
OPPOSITE=dict(w="s",s="w",a="d",d="a")
INTRO=[
    "#############",
    "#@..........#",
    "#..$...#..o.#",
    "#...........#",
    "#....#......#",
    "#..$.....o..#",
    "#...........#",
    "#...o.$.....#",
    "#############",
]
INTRO_SOLUTION="ddsasd ddddddsdw aaaaaaaass ddddddssaaa".replace(" ","")


def step(p,key):
    dx,dy=DIRS[key]
    return p[0]+dx,p[1]+dy


def reachable(start,floor,crates):
    paths={start:""}
    queue=deque([start])
    while queue:
        p=queue.popleft()
        for key in DIRS:
            q=step(p,key)
            if q in floor and q not in crates and q not in paths:
                paths[q]=paths[p]+key
                queue.append(q)
    return paths


def verify(rows,solution,trim=False):
    assert all(len(row)==len(rows[0]) for row in rows)
    floor={(x,y) for y,row in enumerate(rows) for x,c in enumerate(row) if c!="#"}
    crates={(x,y) for y,row in enumerate(rows) for x,c in enumerate(row) if c in "$*"}
    goals={(x,y) for y,row in enumerate(rows) for x,c in enumerate(row) if c in "o*+"}
    starts=[(x,y) for y,row in enumerate(rows) for x,c in enumerate(row) if c in "@+"]
    assert len(starts)==1 and 0<len(crates)==len(goals) and crates!=goals
    p=starts[0]
    pushes=0
    for index,key in enumerate(solution):
        q=step(p,key)
        assert q in floor,(key,p,q)
        if q in crates:
            r=step(q,key)
            assert r in floor and r not in crates,(key,p,q,r)
            crates.remove(q); crates.add(r); pushes+=1
        p=q
        if crates==goals:
            if trim: return solution[:index+1]
            assert index==len(solution)-1,"certificate has moves after completion"
    assert crates==goals
    return pushes


def generate(rng,w,h,count,pulls,wall_count,used):
    full={(x,y) for y in range(1,h-1) for x in range(1,w-1)}
    for _ in range(1800):
        # Random short wall segments, accepting only connected interiors.
        floor=set(full)
        for _ in range(wall_count):
            p=rng.choice(sorted(floor))
            candidate=floor-{p}
            if len(reachable(min(candidate),candidate,set()))==len(candidate):
                floor=candidate
        if len(floor)<count+8: continue
        eligible=[p for p in sorted(floor) if any(step(p,k) in floor and step(step(p,k),k) in floor for k in DIRS)]
        if len(eligible)<count: continue
        goals=set(rng.sample(eligible,count))
        crates=set(goals)
        p=rng.choice(sorted(floor-crates))
        reverse=[]
        seen={tuple(sorted(crates))}
        for _ in range(pulls):
            paths=reachable(p,floor,crates)
            options=[]
            for c in sorted(crates):
                for k in DIRS:
                    # Reverse a forward push in direction k.
                    s=step(c,OPPOSITE[k])
                    q=step(s,OPPOSITE[k])
                    if s not in paths or q not in floor or q in crates: continue
                    new=(crates-{c})|{s}
                    if tuple(sorted(new)) in seen: continue
                    options.append((c,s,q,k,new,paths[s]))
            if not options: break
            # Prefer new states with fewer occupied goals, but still allow
            # temporary reversals and multi-turn crate positioning.
            options.sort(key=lambda o:(len(o[4]&goals),len(o[5])))
            c,s,q,k,new,walk=rng.choice(options[:max(1,len(options)*2//3)])
            reverse.extend(walk)
            reverse.append(OPPOSITE[k])
            crates=new; p=q
            seen.add(tuple(sorted(crates)))
        if len(seen)-1<max(3,pulls//2) or len(crates&goals)>count//2: continue
        # Exclude starting crates from dead corners by construction; all
        # produced states have a concrete inverse path back to the targets.
        rows=[]
        for y in range(h):
            row=[]
            for x in range(w):
                c=(x,y)
                row.append("#" if c not in floor else
                           ("+" if c in goals else "@") if c==p else
                           ("*" if c in goals else "$") if c in crates else
                           "o" if c in goals else ".")
            rows.append("".join(row))
        solution="".join(OPPOSITE[k] for k in reversed(reverse))
        signature=tuple(rows)
        if signature in used: continue
        solution=verify(rows,solution,trim=True)
        verify(rows,solution)
        used.add(signature)
        return rows,solution
    raise RuntimeError(f"generation exhausted: {(w,h,count,pulls,wall_count)}")


def main():
    rng=random.Random(0xFA17254)
    levels=[INTRO]; solutions=[INTRO_SOLUTION]; used={tuple(INTRO)}
    # Three independent showcase puzzles: compact, corridor-rich and warehouse.
    settings=[(9,8,2,12,5),(15,11,3,25,20),(17,11,8,32,18)]
    # 250 distinct original puzzles, in ten difficulty bands by size/box count
    # and generation budget. Witness lengths are not optimal difficulty ratings.
    for i in range(250):
        band=i//25
        w=9+band+(i%3)
        h=7+band//2+(i%2)
        count=2+band
        pulls=10+band*4+(i%5)
        walls=3+band*2+(i%4)
        settings.append((w,h,count,pulls,walls))
    for setting in settings:
        rows,sol=generate(rng,*setting,used)
        levels.append(rows); solutions.append(sol)
    assert len(levels)==len(solutions)==len(used)==254
    stats=[verify(rows,sol) for rows,sol in zip(levels,solutions)]
    (ROOT/"levels.txt").write_text("\n\n".join("\n".join(rows) for rows in levels)+"\n")
    (ROOT/"levels.solutions").write_text("\n".join(solutions)+"\n")
    print(f"Generated {len(levels)} unique original levels; verified solutions to all; witness pushes {min(stats)}–{max(stats)}")


if __name__=="__main__":
    main()
