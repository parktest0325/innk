"""B62. Exercise package and failure paths without a network or a user profile."""
import hashlib
import io
import stat
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import MagicMock, patch

if __package__:
    from . import deploy
else:
    import deploy


class Package(unittest.TestCase):
    def test_reproducible(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(deploy, "files") as files:
            files.return_value = [("innk/innk", b"linux", 0o700), ("sites.py", b"test", 0o600)]
            first, second = Path(tmp) / "one.tar.gz", Path(tmp) / "two.tar.gz"
            self.assertEqual(deploy.package(None, first), deploy.package(None, second))
            with tarfile.open(first) as archive:
                self.assertEqual([(item.name, item.mode) for item in archive],
                                 [("innk/innk", 0o700), ("sites.py", 0o600)])

    def test_b75_excludes_geoip_assets(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(deploy, "files") as files:
            for path in ("innk/data/city.mmdb", "hugo/themes/a/City.MMDB.gz", "innk/dbip-city-lite.csv.gz"):
                files.return_value = [(path, b"fixture", 0o600)]
                with self.subTest(path=path), self.assertRaisesRegex(ValueError, "location database"):
                    deploy.package(None, Path(tmp) / "bad.tar.gz")

    def test_unexpected_archive_paths(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(deploy, "files") as files:
            for path in ("../config", "/other", "innk/.env", "innk//file", "innk/file"):
                with self.subTest(path=path), self.assertRaises(ValueError):
                    files.return_value = [("innk/file", b"one", 0o600), (path, b"two", 0o600)]
                    deploy.package(None, Path(tmp) / "bad.tar.gz")


class HostKeys(unittest.TestCase):
    def connect(self, known):
        with patch.object(deploy.paramiko, "SSHClient") as ssh:
            client = ssh.return_value.__enter__.return_value
            keys = client.get_host_keys.return_value
            keys.lookup.side_effect = known.get
            with deploy.connection("lan.example", 2222, "preview", "", "preview.example"):
                pass
            client.save_host_keys.assert_not_called()
            return keys

    def test_pinned_alias(self):
        key = object()
        keys = self.connect({"[preview.example]:2222": {"example": key}})
        keys.add.assert_called_once_with("[lan.example]:2222", "example", key)

    def test_unknown_alias(self):
        with self.assertRaisesRegex(ValueError, "trusted key"):
            self.connect({})

    def test_never_replace_destination_keys(self):
        keys = self.connect({"[preview.example]:2222": {"example": object()},
                             "[lan.example]:2222": {"other": object()}})
        keys.add.assert_not_called()


class Verification(unittest.TestCase):
    def test_unexpected_script(self):
        sftp, check = MagicMock(), MagicMock()
        original = (deploy.HERE / "check_sites.py").read_bytes()
        directory = MagicMock(st_mode=stat.S_IFDIR | 0o700)
        source = MagicMock(st_mode=stat.S_IFREG | 0o600, st_size=len(original))
        sftp.lstat.side_effect = [directory, source]
        sftp.open.return_value = io.BytesIO(b"x" * len(original))
        with self.assertRaisesRegex(RuntimeError, "Different check script"):
            deploy.verify(None, sftp, "/home/preview/inn-remote-test", check)
        check.assert_not_called()


class Deployment(unittest.TestCase):
    def setUp(self):
        suppress = patch("builtins.print")
        suppress.start()
        self.addCleanup(suppress.stop)
        self.client = MagicMock()
        self.sftp = self.client.open_sftp.return_value.__enter__.return_value
        self.sftp.normalize.return_value = "/home/preview"
        self.sftp.lstat.side_effect = FileNotFoundError
        self.name = "inn-remote-test"
        self.digest = hashlib.sha256(b"sample").hexdigest()
        self.source = Path("bin")
        self.log = []
        for attr in ("execute", "package", "verify"):
            change = patch.object(deploy, attr)
            setattr(self, attr, change.start())
            self.addCleanup(change.stop)
        self.execute.side_effect = ["/home/preview", self.digest + "  sites.tar.gz", ""]
        self.package.side_effect = self.sample

    def sample(self, source, output):
        output.write_bytes(b"sample")
        return self.digest

    def run_deploy(self):
        return deploy.deploy(self.client, self.source, self.name)

    def test_existing_directory(self):
        self.sftp.lstat.side_effect = None
        with self.assertRaises(FileExistsError):
            self.run_deploy()
        self.package.assert_not_called()
        self.sftp.mkdir.assert_not_called()
        self.sftp.put.assert_not_called()

    def test_invalid_target(self):
        self.name = "inn-remote-test-../existing"
        with self.assertRaises(ValueError):
            self.run_deploy()
        self.client.open_sftp.assert_not_called()

    def test_hash_mismatch(self):
        self.execute.side_effect = ["/home/preview", "mismatch  sites.tar.gz"]
        with self.assertRaisesRegex(RuntimeError, "checksum"):
            self.run_deploy()
        self.assertEqual(self.execute.call_count, 2)
        self.verify.assert_not_called()
        self.sftp.rename.assert_not_called()

    def test_check_failure(self):
        self.verify.side_effect = RuntimeError("HTTP failed")
        with self.assertRaisesRegex(RuntimeError, "HTTP failed"):
            self.run_deploy()
        self.sftp.rename.assert_not_called()

    def test_publish_is_last(self):
        self.verify.side_effect = lambda *_: self.log.append("verified")
        self.sftp.rename.side_effect = lambda *_: self.log.append("published")
        self.assertEqual(self.run_deploy(), "/home/preview/" + self.name)
        self.assertEqual(self.log, ["verified", "published"])
        stage = self.sftp.mkdir.call_args.args[0]
        self.sftp.mkdir.assert_called_once_with(stage, 0o700)
        self.sftp.rename.assert_called_once_with(stage, "/home/preview/" + self.name)

    def test_recheck(self):
        self.source = None
        self.run_deploy()
        self.verify.assert_called_once_with(self.client, self.sftp, "/home/preview/" + self.name, None)
        self.package.assert_not_called()
        self.sftp.put.assert_not_called()
        self.sftp.rename.assert_not_called()


if __name__ == "__main__":
    unittest.main()
