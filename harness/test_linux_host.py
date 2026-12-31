"""Linux-only storage, isolation and IPC regression checks."""
import concurrent.futures
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

if sys.platform == "linux":
    from cryptography.exceptions import InvalidTag
    from linux_host import (clear_stale, endpoint, load_key, lock_service,
                            private_dir, protector)


@unittest.skipUnless(sys.platform == "linux", "Linux host")
class LinuxHost(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)

    def test_permissions(self):
        self.folder.chmod(0o755)
        with self.assertRaises(PermissionError):
            private_dir(self.folder)
        self.folder.chmod(0o700)
        load_key(self.folder, "storage.key")
        key = self.folder / "storage.key"
        self.assertEqual(key.stat().st_mode & 0o777, 0o600)
        key.chmod(0o644)
        with self.assertRaises(PermissionError):
            protector(self.folder)
        key.unlink()
        key.symlink_to(self.folder / "other")
        with self.assertRaises(OSError):
            protector(self.folder)

    def test_storage_restart_and_tamper(self):
        seal, _ = protector(self.folder)
        sealed = seal(b"test record")
        self.assertNotEqual(seal(b"test record"), sealed)
        _, unseal = protector(self.folder)
        self.assertEqual(unseal(sealed), b"test record")
        with self.assertRaises(InvalidTag):
            unseal(sealed[:-1] + bytes([sealed[-1] ^ 1]))
        (self.folder / "study.sqlite").touch()
        (self.folder / "storage.key").unlink()
        with self.assertRaises(FileNotFoundError):
            protector(self.folder)

    def test_concurrent_key_creation(self):
        with concurrent.futures.ThreadPoolExecutor(6) as pool:
            keys = list(pool.map(lambda _: load_key(self.folder, "storage.key"), range(24)))
        self.assertEqual(len(set(keys)), 1)

    def test_exclusive_lock_and_collision(self):
        with lock_service(self.folder):
            self.assertIsNone(lock_service(self.folder))
        with lock_service(self.folder):
            path = endpoint(self.folder)
            path.write_text("keep")
            with self.assertRaises(PermissionError):
                clear_stale(path)
            self.assertEqual(path.read_text(), "keep")

    def test_long_endpoint(self):
        path = endpoint(self.folder / ("a" * 100))
        self.addCleanup(path.parent.rmdir)
        self.assertLess(len(os.fsencode(path)), 108)
        self.assertEqual(path.parent.stat().st_mode & 0o777, 0o700)

    def test_project_case(self):
        from procedures import workspace
        with patch.object(Path, "cwd", return_value=self.folder / "Project"):
            upper = workspace()
        with patch.object(Path, "cwd", return_value=self.folder / "project"):
            self.assertNotEqual(upper, workspace())
