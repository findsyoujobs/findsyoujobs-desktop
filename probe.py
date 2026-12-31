import glob,re,sys,collections
rows=collections.defaultdict(list)
for f in sorted(glob.glob(sys.argv[1]+"/*.txt")):
    kind=f.split("/")[-1].split("-")[0].split(".")[0]
    test=None; text=open(f,errors="replace").read()
    parts=re.split(r"^\s+(PASS|FAIL) \[\s*([\d.]+)s\].*?in_chrome::(\w+)\n",text,flags=re.M)
    for i in range(1,len(parts),4):
        how,took,name,body=parts[i:i+4]
        body=body.split("────────────")[0]
        starts=[int(a) for a in re.findall(r"TRACE (\d+) start",body)]
        answers=[(int(a),b) for a,b in re.findall(r"TRACE (\d+) answered (\w+)",body)]
        waits=[f"{b[0]}{a-s}" for s,(a,b) in zip(starts,answers)]
        scan=[int(x) for x in re.findall(r"SCAN (\d+)",body)]; asked=[int(x) for x in re.findall(r"ASKED (\d+)",body)]
        first=asked[0]-scan[0] if scan and asked else None
        all_=scan[:1]+asked; gap=max([b-a for a,b in zip(all_,all_[1:])],default=0)
        rows[(kind,name)].append((how,float(took),first,gap,waits))
        if how=="FAIL": print("==== FAILED",f,name,took); print(body[:9000])
for (kind,name),v in sorted(rows.items()):
    t=sorted(x[1] for x in v); g=sorted(x[3] for x in v)
    print(f"{kind:7} {name[:58]:58} n={len(v):3} failed={sum(x[0]=='FAIL' for x in v)} took {t[0]}..{t[len(t)//2]}..{t[-1]} s, longest silence median {g[len(g)//2]} max {g[-1]} ms")
    for x in sorted(v,key=lambda x:-x[1])[:3]: print("      ",x)
