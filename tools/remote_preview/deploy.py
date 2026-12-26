"""B62. Manual SSH deployment smoke test on a fresh, owner-only Linux directory."""
import argparse
from contextlib import contextmanager
import getpass
import gzip
import hashlib
import io
from pathlib import Path, PurePosixPath
import re
import secrets
import shlex
import stat
import sys
import tarfile
import tempfile
import zipfile

import paramiko

HERE = Path(__file__).resolve().parent
LOCAL = HERE.parent / "local_preview"
ZIP = HERE.parents[1] / "target/inn-local-windows-amd64.zip"


def files(binaries):
    # Only the packaged themes, bundled public assets and checked-in samples.
    # Never copy the developer's working site, client settings, DB or plugin state.
    with zipfile.ZipFile(ZIP) as archive:
        for name in sorted(archive.namelist()):
            if name.startswith(("hugo/themes/im-not-notion-theme/", "innk/themes/default/")):
                yield name, archive.read(name), 0o600
        for name in ("hugo/static/images/editor-cover.png", "hugo/static/blog/notes/images.md/inn.png",
                     "hugo/static/vendor/fuse.min.js", "hugo/static/vendor/pretendardvariable.css",
                     "hugo/static/vendor/woff2/PretendardVariable.woff2", "innk/content/blog/notes/images.assets/inn.png"):
            yield name, archive.read(name), 0o600
        for name in ("Hugo-LICENSE.txt", "Fuse-LICENSE.txt", "Pretendard-LICENSE.txt"):
            yield name, archive.read("bin/" + name), 0o600
    for engine in ("innk", "hugo"):
        for name in (engine, "inn-agent"):
            path = binaries / name
            data = path.read_bytes()
            if not data.startswith(b"\x7fELF"):
                raise ValueError(f"Linux executable required: {path}")
            yield f"{engine}/{name}", data, 0o700
        for name in ("draft.md", "welcome.md", "notes/images.md"):
            # B187. Both sample sites store regular posts under content/blog/.
            source = f"{engine}/content/blog/{name}"
            yield source, (LOCAL / "template" / source).read_bytes(), 0o600
    for name in ("hugo/hugo.toml", "hugo/content/blog/notes/_index.md", "hugo/content/projects/editor.md",
                 "innk/content/blog/private.md", "innk/content/blog/locked.md", "innk/content/projects/editor.md",
                 "innk/content/blog/archive/_index.md", "innk/content/archive/_index.md"):
        yield name, (LOCAL / "template" / name).read_bytes(), 0o600
    config = (LOCAL / "template/innk/config.toml").read_text(encoding="utf8")
    lines = [line for line in config.splitlines() if not line.startswith(("#", "post_password_hash"))]
    yield "innk/config.template.toml", ("\n".join(lines) + "\n").encode(), 0o600
    yield "sites.py", (LOCAL / "sites.py").read_bytes(), 0o600
    for name in ("check_sites.py", "preview.py"):
        yield name, (HERE / name).read_bytes(), 0o600


def package(binaries, target):
    seen = set()
    with (
        target.open("wb") as output,
        gzip.GzipFile(filename="", fileobj=output, mode="wb", mtime=0, compresslevel=3) as compressed,
        tarfile.open(fileobj=compressed, mode="w") as archive,
    ):
        for name, data, mode in files(binaries):
            path = PurePosixPath(name)
            # B75. A reused ZIP may have been created outside the Windows packager.
            if ".mmdb" in name.lower() or "dbip-city" in name.lower():
                raise ValueError(f"Keep the location database outside the preview archive: {name}")
            if (not re.fullmatch(r"[\w./-]+", name) or path.is_absolute() or name != str(path)
                    or any(part.startswith(".") for part in path.parts) or name in seen):
                raise ValueError(f"Invalid package entry {name}")
            seen.add(name)
            entry = tarfile.TarInfo(name)
            entry.mode = mode
            entry.size = len(data)
            archive.addfile(entry, io.BytesIO(data))
    return hashlib.sha256(target.read_bytes()).hexdigest()


@contextmanager
def connection(host, port, user, password, host_key_alias=None):
    with paramiko.SSHClient() as client:
        client.load_host_keys(str(Path.home() / ".ssh/known_hosts"))
        # An explicitly named endpoint may already be pinned under its DNS name.
        # Keep the mapping local to this process and never replace a known destination key.
        if host_key_alias:
            def label(name):
                return name if port == 22 else f"[{name}]:{port}"

            keys = client.get_host_keys()
            source = keys.lookup(label(host_key_alias))
            if not source:
                raise ValueError("No trusted key for the specified alias and port")
            if not keys.lookup(label(host)):
                for key_type, key in list(source.items()):
                    keys.add(label(host), key_type, key)
        client.set_missing_host_key_policy(paramiko.RejectPolicy())
        client.connect(host, port, user, password, allow_agent=False, look_for_keys=False,
                       timeout=15, auth_timeout=15, banner_timeout=15)
        client.get_transport().set_keepalive(20)
        yield client


def execute(client, command):
    stdin, stdout, stderr = client.exec_command(command, timeout=100)
    stdin.channel.shutdown_write()
    result = stdout.read().decode(errors="replace")
    error = stderr.read().decode(errors="replace")
    if stdout.channel.recv_exit_status() != 0:
        raise RuntimeError(error[-1500:] or "Remote command failed")
    return result.strip()


def verify(client, sftp, directory, editor_check=None):
    # A repeat check must use the same pair of test scripts as the current checkout.
    info = sftp.lstat(directory)
    if not stat.S_ISDIR(info.st_mode) or info.st_mode & 0o077:
        raise RuntimeError("Expected a private deployment directory")
    for source in (HERE / "check_sites.py", HERE / "preview.py", LOCAL / "sites.py"):
        name = directory + "/" + source.name
        meta = sftp.lstat(name)
        expected = source.read_bytes()
        if not stat.S_ISREG(meta.st_mode) or meta.st_size != len(expected):
            raise RuntimeError("Unexpected remote file: " + name)
        with sftp.open(name, "rb") as handle:
            if handle.read() != expected:
                raise RuntimeError("Different check script. Deploy to a fresh --name.")
    if editor_check:
        editor_check(client, sftp, directory)
    else:
        print(execute(client, "cd " + shlex.quote(directory) + " && python3 -B check_sites.py"), flush=True)


def deploy(client, binaries, name, editor_check=None):
    if not re.fullmatch(r"inn-remote-test(?:-[a-z0-9-]+)?", name):
        raise ValueError("Use a new directory named inn-remote-test or inn-remote-test-<label>")
    with client.open_sftp() as sftp, tempfile.TemporaryDirectory() as tmp:
        home = sftp.normalize(".")
        if home != execute(client, "pwd -P") or home == "/":
            raise RuntimeError("Use an SSH account with matching shell and SFTP home directories")
        dest = home + "/" + name
        if binaries is None:
            verify(client, sftp, dest, editor_check)
            return dest
        try:
            sftp.lstat(dest)
        except FileNotFoundError:
            pass
        else:
            raise FileExistsError(f"Existing directory preserved: {dest}")
        bundle = Path(tmp) / "sites.tar.gz"
        digest = package(binaries, bundle)
        stage = dest + ".upload-" + secrets.token_hex(6)
        sftp.mkdir(stage, 0o700)
        print(f"Uploading {bundle.stat().st_size:,} bytes to {stage}", flush=True)
        sftp.put(str(bundle), stage + "/sites.tar.gz", confirm=True)
        prefix = "cd " + shlex.quote(stage) + " && "
        actual = execute(client, prefix + "sha256sum sites.tar.gz").split()
        if not actual or actual[0] != digest:
            raise RuntimeError("Upload checksum mismatch. Staging directory left untouched.")
        execute(client, prefix + "umask 077 && tar -xzf sites.tar.gz --no-same-owner")
        sftp.remove(stage + "/sites.tar.gz")
        print("SHA256 OK", digest, flush=True)
        verify(client, sftp, stage, editor_check)
        # Standard SFTP rename refuses an existing destination. Never update a live tree.
        sftp.rename(stage, dest)
        print("Deployed", dest, flush=True)
        return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", required=True)
    parser.add_argument("--user", required=True)
    parser.add_argument("--port", type=int, default=22)
    parser.add_argument("--host-key-alias", help="Known name of the same SSH server when using another address")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--linux", type=Path, help="Directory containing Linux hugo, innk and inn-agent")
    mode.add_argument("--check", action="store_true", help="Re-check an existing B62 deployment without uploading")
    parser.add_argument("--editor", type=Path, help="Also test a Windows im-not-notion checkout on a dedicated account")
    parser.add_argument("--name", default="inn-remote-test")
    args = parser.parse_args()
    if not __debug__ or not sys.stdin.isatty():
        parser.error("Run interactively without -O for password entry and assertions.")
    if not 1 <= args.port <= 65535:
        parser.error("Invalid port.")
    password = getpass.getpass("SSH login> ")
    try:
        editor_check = None
        if args.editor:
            from check_editor import prepare
            editor_check = prepare(args, password)
        with connection(args.host, args.port, args.user, password, args.host_key_alias) as client:
            deploy(client, args.linux, args.name, editor_check)
    except (OSError, ValueError, RuntimeError, paramiko.SSHException) as error:
        raise SystemExit(str(error)) from None


if __name__ == "__main__":
    main()
