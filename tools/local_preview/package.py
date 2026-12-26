"""B44. Build an isolated Windows editor and two loopback sites from known inputs."""
import argparse
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import zipfile

if __package__:
    from .checkouts import parse_sites
else:
    from checkouts import parse_sites

HERE = Path(__file__).resolve().parent
BLOG = HERE.parents[1]
ARCHIVE = BLOG / "target/inn-local-windows-amd64.zip"
MODULES = HERE / "node_modules"


def offline_dependencies():
    # Match the original theme's versions. Dependencies are only needed when building the ZIP.
    deps = json.loads((HERE / "package.json").read_text(encoding="utf-8"))["dependencies"]
    for name, version in deps.items():
        info = MODULES / name / "package.json"
        if not info.exists() or json.loads(info.read_text(encoding="utf-8"))["version"] != version:
            npm = shutil.which("npm.cmd")
            if not npm:
                raise SystemExit("npm.cmd is required to fetch the two Hugo theme dependencies.")
            subprocess.run([npm, "ci", "--ignore-scripts", "--no-fund", "--no-audit"], cwd=HERE, check=True)
            break


def local_partial(path):
    source = path.read_text(encoding="utf-8")
    font = "https://cdn.jsdelivr.net/gh/orioncactus/pretendard@v1.3.9/dist/web/variable/pretendardvariable-dynamic-subset.min.css"
    search = "https://cdn.jsdelivr.net/npm/fuse.js@7.0.0/dist/fuse.min.js"
    if path.name == "head.html":
        source = source.replace('<link rel="preconnect" href="https://cdn.jsdelivr.net" crossorigin>', "")
        source = source.replace(font, "/vendor/pretendardvariable.css")
        # The source theme marks its redundant home title as screen-reader-only.
        source = source.replace("<style>", "<style>\n  .visually-hidden { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); }", 1)
    else:
        source = source.replace(search, "/vendor/fuse.min.js")
    if "cdn.jsdelivr.net" in source:
        raise RuntimeError(f"Update the offline dependencies for {path}")
    return source


def build(editor):
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", BLOG / "target"],
                   cwd=BLOG, check=True)
    npm = shutil.which("npm.cmd")
    if not npm:
        raise SystemExit("npm.cmd is required to build im-not-notion.")
    if not (editor / "node_modules/.bin/tauri.cmd").is_file():
        subprocess.run([npm, "ci"], cwd=editor, check=True)
    subprocess.run([npm, "run", "tauri", "build", "--", "--no-bundle"], cwd=editor, check=True)


# B57. Include just the reviewed source files. Never package installations or backups.
def plugin_sources(root):
    # B181–B184. Only the plugin code belongs here. The Git cache and SSH keys are per site.
    for name, modules in [("verify-image-link", ("links.py",)), ("blog-backup", ("innk_backup.py",)),
                          ("deploy-theme", ()),
                          ("wayback", ("archive_common.py", "web_images.py", "git_archive.py", "git_transport.py",
                                       "session_headers.py", "session_capture.py"))]:
        folder = root / name
        manifest = json.loads((folder / "plugin.json").read_text(encoding="utf-8-sig"))
        if (manifest["name"] != name or manifest.get("local_manual") is not True
                or set(manifest["engines"]) != {"hugo", "innk"} or manifest["entry"] != "main.py"):
            raise ValueError(f"Check the local plugin version for {name}")
        for filename in ["plugin.json", "main.py", *modules]:
            source = folder / filename
            if source.resolve(strict=True) != source or not source.is_file():
                raise ValueError(f"Expected a regular plugin source file at {source}")
            yield source, f"plugins/{name}/{filename}"


def site_sources(hugo, sites):
    yield sites.editor / "src-tauri/target/release/im_not_notion.exe", "INN.local.exe"
    yield BLOG / "target/release/innk.exe", "bin/innk.exe"
    yield hugo, "bin/hugo.exe"
    yield hugo.parent / "LICENSE", "bin/Hugo-LICENSE.txt"
    yield MODULES / "fuse.js/dist/fuse.min.js", "hugo/static/vendor/fuse.min.js"
    yield MODULES / "fuse.js/LICENSE", "bin/Fuse-LICENSE.txt"
    yield HERE / "Pretendard-LICENSE.txt", "bin/Pretendard-LICENSE.txt"
    for asset in ("pretendardvariable.css", "woff2/PretendardVariable.woff2"):
        yield MODULES / "pretendard/dist/web/variable" / asset, "hugo/static/vendor/" + asset
    screenshot = sites.editor / "docs/static/guide-local.png"
    # B58/B62. Distinct basenames keep the sample image checker free of duplicate warnings.
    yield screenshot, "hugo/static/images/editor-cover.png"
    yield screenshot, "hugo/static/blog/notes/images.md/inn.png"
    yield screenshot, "innk/content/blog/notes/images.assets/inn.png"
    seed = HERE / "template"
    for path in sorted(seed.rglob("*")):
        if path.is_file() and not path.is_symlink() and path.suffix in {".cmd", ".ps1", ".json", ".toml", ".md"}:
            yield path, path.relative_to(seed).as_posix()
    for path in sorted((BLOG / "themes/default").iterdir()):
        if path.is_file() and not path.is_symlink() and path.suffix in {".html", ".css", ".js", ".png", ".toml"}:
            yield path, "innk/themes/default/" + path.name
    prefix = "hugo/themes/im-not-notion-theme/"
    for name in ("LICENSE", "theme.toml"):
        yield sites.hugo_theme / name, prefix + name
    for directory in ("layouts", "assets", "static"):
        for path in sorted((sites.hugo_theme / directory).rglob("*")):
            if path.is_file() and not path.is_symlink() and not path.name.startswith("."):
                yield path, prefix + path.relative_to(sites.hugo_theme).as_posix()


# B72. Reuse the reviewed, offline copies, never a working theme or its Git metadata.
def sources(hugo, sites, plugins=None):
    if plugins is not None:
        yield from plugin_sources(plugins.resolve())
    for path, name in site_sources(hugo, sites):
        yield path, name
        if plugins is not None:
            if name.startswith(("innk/themes/", "hugo/themes/")):
                yield path, "plugins/deploy-theme/" + name.split("/", 1)[1]
            elif name == "hugo/hugo.toml" or name.startswith("hugo/content/"):
                yield path, "plugins/deploy-theme/themes/im-not-notion-theme/exampleSite/" + name[5:]


def package(sites, install=None, plugins=None):
    offline_dependencies()
    binary = shutil.which("hugo.exe")
    if not binary:
        raise SystemExit("Install Hugo Extended first.")
    hugo = Path(binary).resolve()
    version = subprocess.check_output([hugo, "version"], text=True).strip()
    if "extended" not in version or "windows/amd64" not in version:
        raise SystemExit("This package needs Hugo Extended for Windows x64.")
    ARCHIVE.parent.mkdir(exist_ok=True)
    # Never zip the running test tree. It may already contain edits, a database or logs.
    with tempfile.NamedTemporaryFile(dir=ARCHIVE.parent, suffix=".zip", delete=False) as handle:
        temporary = Path(handle.name)
    try:
        with zipfile.ZipFile(temporary, "w", zipfile.ZIP_DEFLATED, compresslevel=4) as archive:
            for path, name in sources(hugo, sites, plugins):
                # B75. Reject location databases copied into a theme's static files.
                if ".mmdb" in name.lower() or "dbip-city" in name.lower():
                    raise ValueError(f"Keep the location database outside the preview ZIP: {name}")
                if not path.is_file():
                    raise FileNotFoundError(path)
                if name.endswith(("/layouts/partials/head.html", "/layouts/partials/search.html")):
                    archive.writestr(name, local_partial(path))
                elif name.endswith((".cmd", ".ps1")):
                    # PowerShell 5 reads non-ASCII scripts as the system codepage without a BOM.
                    encoding = "utf-8-sig" if name.endswith(".ps1") else "ascii"
                    archive.writestr(name, path.read_text(encoding="utf-8-sig").replace("\n", "\r\n").encode(encoding))
                else:
                    archive.write(path, name)
        with zipfile.ZipFile(temporary) as archive:
            if (error := archive.testzip()) is not None:
                raise RuntimeError(f"ZIP validation failed: {error}")
        temporary.replace(ARCHIVE)
    finally:
        temporary.unlink(missing_ok=True)
    print(version)
    print(ARCHIVE)
    if install:
        install = install.resolve()
        if install.exists():
            raise SystemExit(f"Existing folder preserved: {install}. Choose a new directory or use the ZIP.")
        install.mkdir(parents=True)
        with zipfile.ZipFile(ARCHIVE) as archive:
            archive.extractall(install)
        print(install / "start.cmd")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--built", action="store_true", help="Use the current release binaries.")
    parser.add_argument("--install", type=Path, help="Extract to a new empty location as well.")
    parser.add_argument("--plugins", type=Path, help="Bundle manual plugins from a trusted checkout.")
    args, sites = parse_sites(parser, BLOG)
    if not args.built:
        build(sites.editor)
    package(sites, args.install, args.plugins)
