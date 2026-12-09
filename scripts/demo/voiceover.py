"""Place a read-through voice recording onto the demo video, one narration line per scene.

Usage: python3 scripts/demo/voiceover.py VOICE.wav VIDEO.mp4 OUT.mp4
The line boundaries in SEGMENTS were found from pauses (ffmpeg silencedetect) and checked
against a whisper.cpp transcript of the take; adjust them for a new take.
"""
import subprocess, sys

voice, video, out = sys.argv[1:4]
VIDEO_LEN = 88.0
# (scene start in the video, line start in the take, line end in the take)
SEGMENTS = [
    (0, 4.25, 12.99), (6, 13.35, 21.24), (17, 21.95, 29.92), (25, 30.78, 35.13),
    (31, 36.00, 38.45), (34, 39.60, 41.93), (38, 43.12, 48.16), (43, 48.96, 53.60),
    (48, 54.95, 61.72), (61, 63.52, 69.22), (73, 70.32, 85.12),
]
plan, prev_end = [], 0.0
for i, (scene, a, b) in enumerate(SEGMENTS):
    d = b - a
    start = max(scene + 0.15, prev_end + 0.2)
    tempo = 1.0
    if i == len(SEGMENTS) - 1 and start + d > VIDEO_LEN - 0.4:
        tempo = d / (VIDEO_LEN - 0.4 - start)
    plan.append((start, a, b, tempo))
    prev_end = start + d / tempo
    print(f"line {i+1:2}: scene {scene:4.1f}s  plays {start:5.2f}-{prev_end:5.2f}  tempo {tempo:.3f}")

clean = "highpass=f=80,afftdn=nf=-25,loudnorm=I=-16:TP=-1.5:LRA=11"
parts = [f"[1:a]{clean},aresample=48000,asplit={len(plan)}" + "".join(f"[s{k}]" for k in range(len(plan)))]
for k, (start, a, b, tempo) in enumerate(plan):
    ms = int(start * 1000)
    t = f",atempo={tempo:.4f}" if tempo != 1.0 else ""
    parts.append(f"[s{k}]atrim={a}:{b},asetpts=PTS-STARTPTS{t},afade=t=in:d=0.04,"
                 f"afade=t=out:st={max(0,(b-a)/tempo-0.06):.3f}:d=0.06,adelay={ms}|{ms}[v{k}]")
parts.append("".join(f"[v{k}]" for k in range(len(plan))) +
             f"amix=inputs={len(plan)}:normalize=0,apad,atrim=0:{VIDEO_LEN}[aout]")
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", video, "-i", voice,
                "-filter_complex", ";".join(parts), "-map", "0:v", "-map", "[aout]",
                "-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-shortest", out], check=True)
print("wrote", out)
