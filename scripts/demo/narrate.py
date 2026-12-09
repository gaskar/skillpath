import subprocess, json, sys, os
D = sys.argv[1]; video = sys.argv[2]; out = sys.argv[3]; rate = int(sys.argv[4])
lines = [
 (0, "This is skillpath, built in Rust with Leptos. Sam is a TypeScript developer who has to learn Rust. His profile stores skills, levels, experience and a goal."),
 (6, "Gap analysis starts from the skill graph. I remove Macros and add Docker; each edit makes a new path version."),
 (17, "The learning path puts prerequisites first and skips what Sam knows. Each step compares TypeScript with Rust."),
 (25, "A progress check grades my answer from the transfer table and marks the step done."),
 (31, "Home shows my progress and what comes next."),
 (34, "Now the path changes: I drop Lifetimes."),
 (38, "The version diff shows what was kept and dropped. My finished step carries over."),
 (43, "The agent feature is the Tutor. It stays on topic and declines the weather."),
 (48, "In scope, Claude calls read-only tools on my profile and path, and the answer is labelled as the agent's."),
 (61, "When I ask for a change, it comes back as a proposal with a dry-run diff. Nothing changes until I accept."),
 (74, "And when the LLM fails, here a forced timeout, there is no error page: the graph answer, a labelled notice, the Agent offline chip, and Retry. Malformed replies get one repair retry, then the same fallback. That's skillpath."),
]
def dur(f):
    return float(subprocess.check_output(["ffprobe","-v","error","-show_entries","format=duration","-of","csv=p=0",f]).decode())
t = 0.0; plan = []
for i,(start,text) in enumerate(lines):
    f = f"{D}/l{i}.aiff"
    subprocess.run(["say","-v","Samantha","-r",str(rate),"-o",f,text],check=True)
    s = max(start + 0.2, t + 0.25); d = dur(f); t = s + d; plan.append((f,s,d,start))
for f,s,d,start in plan: print(f"{start:5.1f} -> {s:5.2f}..{s+d:5.2f}  (+{s-start:4.1f} late)")
print("END", round(t,2))
if t > 87.7: print("TOO LONG"); sys.exit(3)
inputs = ["-i", video]; filt = []
for k,(f,s,d,_) in enumerate(plan):
    inputs += ["-i", f]; ms = int(s*1000); filt.append(f"[{k+1}:a]adelay={ms}|{ms},aresample=48000[a{k}]")
filt.append("".join(f"[a{k}]" for k in range(len(plan))) + f"amix=inputs={len(plan)}:normalize=0,apad,atrim=0:88[aout]")
subprocess.run(["ffmpeg","-v","error","-y",*inputs,"-filter_complex",";".join(filt),"-map","0:v","-map","[aout]","-c:v","copy","-c:a","aac","-b:a","160k","-shortest",out],check=True)
print("wrote", out, round(dur(out),2))
