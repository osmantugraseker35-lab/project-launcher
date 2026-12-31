# projeler.json'daki projelerin son sürümlerine bakıp katalog.json yazar. gh gerekir.
import json, pathlib, re, subprocess, sys, urllib.request

OWNER = "osmantugraseker35-lab"
ROOT = pathlib.Path(__file__).resolve().parent.parent


def api(path):
    r = subprocess.run(["gh", "api", path], capture_output=True, text=True, encoding="utf-8")
    if r.returncode == 0:
        return json.loads(r.stdout)
    if "Not Found" in r.stdout + r.stderr:
        return None
    sys.exit(f"{path}: {r.stderr.strip()}")


def address(project):
    """Deponun şimdiki adı: yeni ad yoksa eskisi denenir. Başka hesaba geçmiş depo alınmaz."""
    for name in (project.get("repo"), project["depo"]):
        repo = name and api(f"repos/{OWNER}/{name}")
        if repo and repo["owner"]["login"] == OWNER:
            return repo["name"]
    return None


def release_info(repo, names, wanted):
    release = api(f"repos/{OWNER}/{repo}/releases/latest")
    if not release:
        return None
    assets = {a["name"]: a for a in release["assets"]}
    if "surum.json" in assets:
        with urllib.request.urlopen(assets["surum.json"]["browser_download_url"]) as res:
            info = json.load(res)
        # Başlatıcı da yalnızca bu iki adı kabul eder.
        if info["dosya"] not in {f"{n}.exe" for n in names}:
            sys.exit(f"{repo}: beklenmeyen dosya adı {info['dosya']}")
        return info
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
    row = {k: p[k] for k in ("depo", "ad", "aciklama", "name", "about")}
    repo = address(p)
    if repo and repo != p["depo"]:
        row["adres"] = repo
    info = repo and release_info(repo, (p["depo"], repo), p.get("dosya"))
    if info:
        row["yayin"] = info
    rows.append(row)
    print(p["depo"], repo or "?", info["surum"] if info else "-")

(ROOT / "katalog.json").write_text(
    json.dumps({"projeler": rows}, ensure_ascii=False, indent=1), encoding="utf-8")
