#!/usr/bin/env python3
"""Bir videoyu izler ve dinler: kesmeler, kareler, konuşma, ses düzeyi, müzik ritmi.

Kullanım: izle.py video.mp4 [çıktı-klasörü] [--dil tr] [--model small] [--konusmasiz]
Çıktı: rapor.txt, kareler.jpg (üstünde saniye yazan kare tablosu), ses.png, rapor.json
Gerekenler: ffmpeg; pip install faster-whisper librosa soundfile pillow matplotlib
"""
import argparse, json, re, subprocess, sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw


def run(*a):
    return subprocess.run(a, capture_output=True, text=True, errors="replace")


def probe(v):
    d = json.loads(run("ffprobe", "-v", "error", "-show_streams", "-show_format", "-of", "json", v).stdout)
    s = next(x for x in d["streams"] if x["codec_type"] == "video")
    n, m = map(int, s["avg_frame_rate"].split("/"))
    return dict(sure=float(d["format"]["duration"]), en=s["width"], boy=s["height"], fps=round(n / max(m, 1), 2),
                ses=any(x["codec_type"] == "audio" for x in d["streams"]))


def small_frames(v, fps=10, w=48, h=48):
    """Küçük kareler: kesme ve donukluk ölçümü için."""
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", v, "-vf", f"fps={fps},scale={w}:{h}", "-f", "rawvideo",
                        "-pix_fmt", "rgb24", "-"], capture_output=True)
    return np.frombuffer(p.stdout, np.uint8).reshape(-1, h, w, 3).astype(np.int16)


def cuts_and_stills(f, fps=10):
    d = np.abs(np.diff(f, axis=0)).mean((1, 2, 3))
    cuts = []
    for i, x in enumerate(d):
        near = np.median(d[max(0, i - 6):i + 7])
        if x > 18 and x > 3 * near + 6 and (not cuts or (i + 1) / fps - cuts[-1] > 0.25):
            cuts.append(round((i + 1) / fps, 1))
    still, start = [], None
    for i, x in enumerate(list(d) + [99]):
        if x < 0.35:
            start = i if start is None else start
        else:
            if start is not None and (i - start) / fps >= 1.5:
                still.append([round(start / fps, 1), round(i / fps, 1)])
            start = None
    return cuts, still


def sheet(v, info, cuts, out, n=32, cols=8):
    """İlk 3 saniye sık, kalanı eşit aralıklı; her kareye saniyesi yazılır."""
    D = info["sure"]
    t = [x / 2 for x in range(6) if x / 2 < D]
    t += list(np.linspace(3, max(3.1, D - 0.1), n - len(t))) if D > 3 else []
    w = 200 if info["boy"] > info["en"] else 320
    h = round(w * info["boy"] / info["en"])
    cols = cols if w == 200 else 5
    S = Image.new("RGB", (cols * w, -(-len(t) // cols) * (h + 16)))
    dr = ImageDraw.Draw(S)
    for i, x in enumerate(t):
        p = subprocess.run(["ffmpeg", "-v", "error", "-ss", f"{x:.2f}", "-i", v, "-frames:v", "1", "-vf",
                            f"scale={w}:{h}", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], capture_output=True).stdout
        if len(p) == w * h * 3:
            X, Y = i % cols * w, i // cols * (h + 16)
            S.paste(Image.frombytes("RGB", (w, h), p), (X, Y + 16))
            dr.text((X + 4, Y + 2), f"{x:.1f} sn", fill="yellow")
    S.save(out, quality=86)


def listen(wav, out, cuts):
    import librosa
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    y, sr = librosa.load(wav, sr=22050, mono=True)
    rms = librosa.feature.rms(y=y, hop_length=512)[0]
    db = 20 * np.log10(rms + 1e-6)
    t = librosa.times_like(rms, sr=sr, hop_length=512)
    tempo, beats = librosa.beat.beat_track(y=y, sr=sr)
    beats = librosa.frames_to_time(beats, sr=sr)
    on = librosa.onset.onset_detect(y=y, sr=sr, units="time")
    fig, a = plt.subplots(2, 1, figsize=(14, 6), sharex=True)
    a[0].plot(t, db, lw=.8)
    a[0].set_ylabel("dB")
    for c in cuts:
        a[0].axvline(c, color="tab:orange", lw=.8)
    M = librosa.power_to_db(librosa.feature.melspectrogram(y=y, sr=sr, n_mels=96), ref=np.max)
    a[1].imshow(M, origin="lower", aspect="auto", extent=[0, len(y) / sr, 0, 96], cmap="magma")
    fig.tight_layout()
    fig.savefig(out, dpi=90)
    quiet, s = [], None
    for x, q in zip(list(t) + [t[-1] + 1], list(db < -45) + [False]):
        if q and s is None:
            s = x
        elif not q and s is not None:
            if min(x, len(y) / sr) - s >= .6:
                quiet.append([round(float(s), 1), round(min(float(x), len(y) / sr), 1)])
            s = None
    hit = [c for c in cuts if len(on) and np.abs(on - c).min() <= .12]
    return dict(tempo=round(float(np.atleast_1d(tempo)[0])), vurus=[round(float(b), 2) for b in beats], sessizlik=quiet,
                kesme_sese_oturan=f"{len(hit)}/{len(cuts)}")


def loudness(v):
    e = run("ffmpeg", "-hide_banner", "-i", v, "-af", "ebur128=peak=true", "-f", "null", "-").stderr
    g = lambda p: float(m[-1]) if (m := re.findall(p, e)) else None
    return dict(lufs=g(r"I:\s+(-?[\d.]+) LUFS"), tepe=g(r"Peak:\s+(-?[\d.]+) dBFS"))


def transcribe(wav, dil, model):
    from faster_whisper import WhisperModel
    m = WhisperModel(model, device="cpu", compute_type="int8", cpu_threads=4)
    import librosa
    y, _ = librosa.load(wav, sr=16000, mono=True)
    seg, info = m.transcribe(y, language=dil, word_timestamps=True, vad_filter=True)
    w = [[round(float(x.start), 2), round(float(x.end), 2), x.word.strip(), round(float(x.probability), 2)] for s in seg for x in s.words]
    return info.language, w


def main():
    p = argparse.ArgumentParser()
    p.add_argument("video"); p.add_argument("cikti", nargs="?")
    p.add_argument("--dil", default="tr"); p.add_argument("--model", default="small"); p.add_argument("--konusmasiz", action="store_true")
    a = p.parse_args()
    out = Path(a.cikti or Path(a.video).with_suffix("")).resolve()
    out.mkdir(parents=True, exist_ok=True)
    i = probe(a.video)
    cuts, still = cuts_and_stills(small_frames(a.video))
    sheet(a.video, i, cuts, out / "kareler.jpg")
    R = dict(i, kesmeler=cuts, donuk=still)
    D = i["sure"]
    L = [f"{Path(a.video).name}: {D:.1f} sn, {i['en']}x{i['boy']}, {i['fps']} fps",
         f"Kesme: {len(cuts)} (ortalama çekim {D / (len(cuts) + 1):.1f} sn), ilk 3 saniyede {sum(c < 3 for c in cuts)}: {cuts}",
         f"Donuk görüntü (1,5 sn ve üstü): {still or 'yok'}"]
    if i["ses"]:
        wav = str(out / "ses.wav")
        run("ffmpeg", "-y", "-v", "error", "-i", a.video, "-ac", "1", "-ar", "22050", wav)
        s = listen(wav, out / "ses.png", cuts); n = loudness(a.video); R.update(s, **n)
        L += [f"Ses: {n['lufs']} LUFS, tepe {n['tepe']} dB, tempo ~{s['tempo']}, sessizlik: {s['sessizlik'] or 'yok'}",
              f"Ses vuruşuna oturan kesme: {s['kesme_sese_oturan']}"]
        if not a.konusmasiz:
            dil, w = transcribe(wav, a.dil, a.model); R["kelimeler"] = w
            if w:
                gaps = [[x[1], y[0]] for x, y in zip(w, w[1:]) if y[0] - x[1] >= .7]
                talk = sum(x[1] - x[0] for x in w)
                L += [f"Konuşma ({dil}): ilk kelime {w[0][0]} sn, {len(w)} kelime, hız {len(w) / max(w[-1][1] - w[0][0], .1):.1f} kelime/sn, uzun boşluklar: {gaps or 'yok'}",
                      "Emin olunamayan kelimeler: " + (", ".join(f"{x[2]}@{x[0]}" for x in w if x[3] < .5) or "yok"),
                      "Metin: " + " ".join(x[2] for x in w)]
            else:
                L.append("Konuşma: duyulmadı")
        Path(wav).unlink(missing_ok=True)
    else:
        L.append("Ses kanalı yok")
    (out / "rapor.json").write_text(json.dumps(R, ensure_ascii=False))
    (out / "rapor.txt").write_text("\n".join(L) + "\n")
    print("\n".join(L))


if __name__ == "__main__":
    sys.exit(main())
