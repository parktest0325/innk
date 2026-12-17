"""B41. 현재 OS용 실행 파일과 기본 테마, 배포 예시만 담은 릴리스 파일을 만든다."""
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
EXE = "innk.exe" if os.name == "nt" else "innk"
TARGET = ROOT / "target"
THEME = Path("themes/default")
EXAMPLES = ("config.production.example.toml", "innk.service.example", "Caddyfile.example")


def package():
    subprocess.run(["cargo", "build", "--locked", "--release", "--target-dir", TARGET],
                   cwd=ROOT, check=True)
    name = f"innk-{platform.system().lower()}-{platform.machine().lower()}.zip"
    with tempfile.TemporaryDirectory(dir=TARGET) as tmp:
        stage = Path(tmp) / "release"
        (stage / THEME).mkdir(parents=True)
        (stage / "content").mkdir()
        shutil.copy2(TARGET / "release" / EXE, stage / EXE)
        for filename in EXAMPLES:
            shutil.copy2(ROOT / "deploy" / filename, stage / filename)
        for file in (ROOT / THEME).iterdir():
            if file.is_file() and not file.is_symlink() and (
                file.suffix == ".html" or file.name in {"theme.toml", "style.css", "article.js", "share.png", "favicon.svg"}
            ):
                shutil.copy2(file, stage / THEME / file.name)
        # 현재 개발 환경의 로그인 설정에 의존하지 않고 빈 디렉터리에서 검사한다.
        env = {k: v for k, v in os.environ.items() if not k.startswith("BLOG_")}
        subprocess.run([stage / EXE, "check", "--production", "--config", EXAMPLES[0]],
                       cwd=stage, env=env, check=True)
        archive = Path(tmp) / name
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as output:
            for file in sorted(stage.rglob("*")):
                # B75. MMDB is supplied separately by the site operator.
                if ".mmdb" in file.name.lower() or "dbip-city" in file.name.lower():
                    raise ValueError(f"Keep the location database outside the release: {file.name}")
                output.write(file, file.relative_to(stage))
        archive.replace(TARGET / name)
    print(TARGET / name)


if __name__ == "__main__":
    package()
