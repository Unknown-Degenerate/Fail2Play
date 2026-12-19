#!/usr/bin/env python3
"""Rank a completed local Smite sweep without confusing virtual and CPU time."""
import argparse
import collections
import csv
import statistics

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("csv")
    parser.add_argument("--max-core-percent", type=float, default=10,
                        help="maximum projected average CPU for one Smite per logical core")
    args = parser.parse_args()
    if not 0 < args.max_core_percent <= 100:
        parser.error("CPU bound must be in (0,100]")
    groups = collections.defaultdict(list)
    with open(args.csv, newline="") as file:
        for row in csv.DictReader(file):
            groups[tuple(int(row[k]) for k in ("interval_ms","noise_pct","pressure_pct"))].append(row)
    if not groups:
        parser.error("empty report")
    keys = {(i,n,p) for i in (60,90,120,180) for n in (0,1,5) for p in (100,150)}
    opponents = {"survivor","seer-pure","seer","hunter","master-pilot"}
    coverage = {(int(r["seed"]),r["opponent"]) for records in groups.values() for r in records}
    if (set(groups) != keys or {op for _,op in coverage} != opponents or
        len(coverage) != len({seed for seed,_ in coverage})*len(opponents) or
        any(len(rows)!=len(coverage) or {(int(r["seed"]),r["opponent"]) for r in rows}!=coverage
            for rows in groups.values())):
        parser.error("incomplete or inconsistent sweep; do not rank partial data")
    ranked=[]
    for params,rows in groups.items():
        wins=[r for r in rows if r["outcome"]=="win"]
        hard=[r for r in rows if r["opponent"] in {"survivor","seer-pure"}]
        hard_wins=sum(r["outcome"]=="win" for r in hard)
        time=sum(int(r["virtual_ms"]) for r in rows)
        if time<=0: parser.error("invalid virtual time")
        cpu=sum(int(r["smite_cpu_us"]) for r in rows)/(10*time)
        peak=max(int(r["max_step_cpu_us"]) for r in rows)/1000
        median=statistics.median([int(r["virtual_ms"])/1000 for r in wins]) if wins else float("inf")
        ranked.append((cpu<=args.max_core_percent and peak<params[0],hard_wins,len(wins),median,cpu,peak,params))
    ranked.sort(key=lambda r:(not r[0],-r[1],-r[2],r[3],r[4]))
    print("interval noise pressure | hard wins | all wins | median win s | projected core % | max step ms | eligible")
    for ok,hard,wins,median,cpu,peak,(interval,noise,pressure) in ranked:
        print(f"{interval:8} {noise:5} {pressure:8} | {hard:9} | {wins:8} | {median:12.2f} | {cpu:16.3f} | {peak:11.3f} | {ok}")
    print("Projected active-play CPU only; not a measured live SSH/container quota. Validate on independent seeds.")
if __name__=="__main__":
    main()
