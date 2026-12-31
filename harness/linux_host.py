"""Single-user Linux storage and IPC. Keep these files on a local filesystem."""
import fcntl
import hashlib
import os
from pathlib import Path
import secrets
import stat
import tempfile


def private_dir(path):
    if not path.is_absolute():
        raise ValueError("Use an absolute state directory")
    path.mkdir(mode=0o700, parents=True, exist_ok=True)
    info = path.lstat()
    if (not stat.S_ISDIR(info.st_mode) or info.st_uid != os.geteuid()
            or info.st_mode & 0o077):
        raise PermissionError("Expected a private, user-owned directory (0700)")
    return path


def check_file(fd):
    info = os.fstat(fd)
    if (not stat.S_ISREG(info.st_mode) or info.st_uid != os.geteuid()
            or info.st_nlink != 1 or info.st_mode & 0o077):
        raise PermissionError("Expected a private, user-owned file (0600)")


def lock_service(folder):
    fd = os.open(folder / "hub.lock", os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    lock = os.fdopen(fd, "r+b")
    try:
        check_file(fd)
        fcntl.flock(fd, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        lock.close()
        return None
    except Exception:
        lock.close()
        raise
    return lock


def read_secret(path):
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK), "rb") as src:
        check_file(src.fileno())
        data = src.read(129)
        if not 32 <= len(data) <= 128:
            raise ValueError("Invalid secret length")
        return data


def provision(path, value):
    # Publish a fully written file without replacing a concurrent winner.
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as tmp:
        try:
            tmp.write(value)
            tmp.flush()
            os.fsync(tmp.fileno())
            os.link(tmp.name, path)
        except FileExistsError:
            pass
        finally:
            os.unlink(tmp.name)


def load_key(folder, name):
    path = private_dir(folder) / name
    fd = os.open(folder / ".init.lock", os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "r+b") as guard:
        check_file(fd)
        fcntl.flock(guard, fcntl.LOCK_EX)
        if not path.exists():
            if name == "storage.key" and ((folder / "auth.bin").exists()
                    or any(folder.glob("*.sqlite"))):
                raise FileNotFoundError("Missing storage.key. Restore the original state key.")
            provision(path, secrets.token_bytes(32))
        data = read_secret(path)
        if len(data) != 32:
            raise ValueError("Invalid key length")
        return data


def protector(folder):
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
    cipher = AESGCM(load_key(folder, "storage.key"))
    context = b"accord-local-v1"

    def wrap(data):
        nonce = secrets.token_bytes(12)
        return nonce + cipher.encrypt(nonce, data, context)

    def unwrap(data):
        return cipher.decrypt(data[:12], data[12:], context)

    return wrap, unwrap


def endpoint(folder):
    # sockaddr_un has a short path limit. Bind only inside a private directory.
    path = folder / "hub.sock"
    if len(os.fsencode(path)) >= 108:
        tag = hashlib.sha256(os.fsencode(folder)).hexdigest()[:24]
        path = private_dir(Path("/tmp") / f"accord-{os.geteuid()}-{tag}") / "hub.sock"
    return path


def clear_stale(path):
    try:
        info = path.lstat()
    except FileNotFoundError:
        return
    if not stat.S_ISSOCK(info.st_mode) or info.st_uid != os.geteuid():
        raise PermissionError("Refusing to replace a non-service endpoint")
    path.unlink()
