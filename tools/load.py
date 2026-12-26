#!/usr/bin/env python3
"""How many PDFs a second: many made-up people through one template, by the program or by a server.
    python3 tools/load.py tests/migrate/bigfive/report.lua tests/migrate/bigfive/people 500
    python3 tools/load.py http://127.0.0.1:8787/api/documents/Report/pdf people 200 --header "Authorization: Bearer $KEY" --workers 8
Every PDF is made from another payload. Checks that each is there and whole."""
import argparse, concurrent.futures, copy, glob, json, os, random, resource, subprocess, sys, tempfile, time, urllib.request
import numpy as np
HERE = os.path.dirname(os.path.abspath(__file__))
p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("target"); p.add_argument("payloads"); p.add_argument("count", type=int); p.add_argument("--header", action="append", default=[]); p.add_argument("--workers", type=int, default=os.cpu_count()); p.add_argument("--options", default="")
a = p.parse_args()
base, r = [json.load(open(f, encoding="utf-8")) for f in sorted(glob.glob(f"{a.payloads}/*.json"))], random.Random(1)

def other(v, seed, key=""):
    """The same shape with other numbers, within what the examples have."""
    if isinstance(v, dict): return {k: other(x, seed, k) for k, x in v.items()}
    if isinstance(v, list): return [other(x, seed, key) for x in v]
    if isinstance(v, bool) or not isinstance(v, (int, float)): return v
    return type(v)(v if v > 1000 else max(1, min(100 if v > 10 else 10 if v > 5 else 5, v + r.randint(-2, 2))))

people = [other(copy.deepcopy(base[i % len(base)]), i) for i in range(a.count)]
took, bad = [], []
with tempfile.TemporaryDirectory() as tmp:
    t0 = time.perf_counter()
    if a.target.startswith("http"):
        heads = {"content-type": "application/json", **dict(h.split(": ", 1) for h in a.header)}
        def one(i):
            t = time.perf_counter()
            try: b = urllib.request.urlopen(urllib.request.Request(a.target, method="POST", headers=heads, data=json.dumps({"payload": people[i]}).encode()), timeout=120).read()
            except Exception as e: return time.perf_counter() - t, str(e)
            open(f"{tmp}/{i}.pdf", "wb").write(b)
            return time.perf_counter() - t, None
        with concurrent.futures.ThreadPoolExecutor(a.workers) as pool:
            for t, e in pool.map(one, range(a.count)): took.append(t); bad += [e] if e else []
    else:
        # One process for each part of the people, as a program would do it.
        def part(k):
            json.dump([{**q, "n__": i} for i, q in list(enumerate(people))[k::a.workers]], open(f"{tmp}/{k}.json", "w"))
            x = subprocess.run([f"{HERE}/../target/release/lilavati", a.target, "--payload", f"{tmp}/{k}.json", "-o", f"{tmp}/{{n__}}.pdf", *a.options.split()], capture_output=True, text=True)
            return x.stderr if x.returncode else None
        with concurrent.futures.ThreadPoolExecutor(a.workers) as pool: bad += [e for e in pool.map(part, range(a.workers)) if e]
    seconds = time.perf_counter() - t0
    files = [f"{tmp}/{i}.pdf" for i in range(a.count)]
    sizes = [os.path.getsize(f) if os.path.exists(f) else 0 for f in files]
    bad += [f"{f} is missing or cut off" for f, s in zip(files, sizes) if s < 500 or open(f, "rb").read(5) != b"%PDF-" or not open(f, "rb").read().rstrip().endswith(b"%%EOF")]
    print(f"{a.count} PDFs in {seconds:.1f} s: {a.count / seconds:.0f} a second, with {a.workers} at once. {sum(sizes) / 1024 / max(a.count, 1):.0f} KB each" + (f". Half took less than {np.median(took) * 1000:.0f} ms, 95 % less than {np.percentile(took, 95) * 1000:.0f} ms" if took else f". At most {resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss // 1024} MB of memory"))
    print(f"{len(bad)} went wrong" + "".join(f"\n  {b[:200]}" for b in bad[:5]))
sys.exit(bool(bad))
