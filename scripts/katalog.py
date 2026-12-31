# projeler.json'daki projelerin son sürümlerine bakıp katalog.json yazar. gh gerekir.
import json, pathlib, re, subprocess, sys, urllib.request

OWNER = "osmantugraseker35-lab"
ROOT = pathlib.Path(__file__).resolve().parent.parent


def latest(repo):
    r = subprocess.run(["gh", "api", f"repos/{OWNER}/{repo}/releases/latest"],
                       capture_output=True, text=True, encoding="utf-8")
    if r.returncode == 0:
        return json.loads(r.stdout)
    if "Not Found" in r.stdout + r.stderr:
        return None
    sys.exit(f"{repo}: {r.stderr.strip()}")


def release_info(repo, wanted):
    aliases = {
        "hece": "turkish-lang",
        "beraber": "collab-editor",
        "sapma": "api-diff",
        "kanca": "webhook-delivery",
        "baski-kontrol": "print-check",
        "defter": "pure-python-sql",
        "cogunluk": "raft-playground",
        "arabul": "static-search",
        "kilit": "pg-lock-check",
        "gerisar": "python-rewind",
        "cizelge": "school-timetable",
        "kordugum": "regex-doctor",
        "kaynak": "structural-merge",
        "suret": "e-invoice-checker"
    }
    if repo in aliases:
        repo = aliases[repo]
        wanted = repo + ".exe"
    release = latest(repo)
    if not release:
        return None
    assets = {a["name"]: a for a in release["assets"]}
    if not wanted and "surum.json" in assets:
        with urllib.request.urlopen(assets["surum.json"]["browser_download_url"]) as res:
            return json.load(res)
    asset = assets.get(wanted)
    if not asset:
        return None
    digest = re.fullmatch(r"sha256:([0-9a-f]{64})", asset.get("digest") or "")
    if not digest:
        sys.exit(f"{repo}: {wanted} için GitHub özeti yok")
    return {"surum": release["tag_name"].removeprefix("v"), "etiket": release["tag_name"],
            "dosya": wanted, "boyut": asset["size"], "sha256": digest[1]}


rows = []
for p in json.loads((ROOT / "projeler.json").read_text(encoding="utf-8")):
    row = {k: p[k] for k in ("depo", "ad", "aciklama")}
    info = release_info(p["depo"], p.get("dosya"))
    if info:
        row["yayin"] = info
    rows.append(row)
    print(p["depo"], info["surum"] if info else "-")

(ROOT / "katalog.json").write_text(
    json.dumps({"projeler": rows}, ensure_ascii=False, indent=1), encoding="utf-8")
