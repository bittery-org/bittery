"""Public CLI and direct HTTPS flow, Unix only, using temporary data and PostgreSQL 18.

python3 scripts/self-hosting/protected-backups.py apps/server/target/debug/bittery-server \
    apps/desktop/src-tauri/target/bundle-resources/postgresql/bin [native-test-binary]

Build the optional native test binary with cargo test --no-run --lib -p bittery-client-native
in packages/client-runtime. The test name is restored_server_with_native_pinning.
"""
import errno
import fcntl
import hashlib
import json
import os
from pathlib import Path
import pty
import re
import select
import socket
import ssl
import subprocess as sp
import sys
import tempfile
import time

binary, pg = (Path(arg).resolve() for arg in sys.argv[1:3])
native = Path(sys.argv[3]).resolve() if len(sys.argv) > 3 else None
server = None


def command(*args, key=None, refused=False):
    live = sp.run([binary, *args], env=env, cwd=root, input=key, capture_output=True, timeout=240)
    if key:
        assert key.strip() not in live.stdout + live.stderr
    if (live.returncode != 0) != refused:
        raise AssertionError(f"Unexpected result from {args[:1]}: {live.returncode}")
    if args == ("address",) and refused:
        assert not live.stdout and b"/open#" not in live.stderr
    return live.stdout.decode().strip()


def start(folder):
    global server, port
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    env.update(BITTERY_DATA_DIR=str(folder), PORT=str(port),
               BITTERY_HTTPS_URL=f"https://home.test:{port}")
    with log.open("ab") as out:
        server = sp.Popen([binary], env=env, cwd=root, stdout=out, stderr=out)
    for _ in range(6000):
        if server.poll() is not None:
            raise AssertionError("Server startup failed: " + "\n".join(line for line in log.read_text().splitlines() if "ERROR" in line or "FATAL" in line)[-1000:])
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=1):
                return
        except OSError:
            time.sleep(.1)
    raise AssertionError("Server startup timed out")


def stop():
    global server
    if server is not None and server.poll() is None:
        server.terminate()
        assert server.wait(timeout=45) == 0
    server = None


def sql(statement):
    socket_dir = Path((Path(env["BITTERY_DATA_DIR"]) / "postgres" / "postmaster.pid").read_text().splitlines()[4])
    return sp.check_output([pg / "psql", "-XAtq", "-v", "ON_ERROR_STOP=1",
                            "-h", socket_dir, "-U", "bittery", "-d", "postgres", "-c", statement],
                           env=env, cwd=root).decode().strip()


def setup():
    # The paper key is generated at the real terminal. Never echo it or write it to disk.
    child, terminal = pty.fork()
    if child == 0:
        os.chdir(root)
        os.execve(binary, [binary, "backup", "setup", drive], env)
    output = b""
    try:
        while b"(hidden): " not in output:
            assert select.select([terminal], [], [], 30)[0]
            output += os.read(terminal, 4096)
        key = re.search(rb"AGE-SECRET-KEY-PQ-1[A-Z0-9]+", output)[0] + b"\n"
        time.sleep(.1)
        os.write(terminal, key)
        # On macOS, exit waits until the pseudo-terminal has drained.
        while select.select([terminal], [], [], 120)[0]:
            try:
                if not os.read(terminal, 4096):
                    break
            except OSError as error:
                if error.errno != errno.EIO:
                    raise
                break
        assert os.waitpid(child, 0)[1] == 0
        return key
    finally:
        os.close(terminal)


def native_pin(address, accepted):
    if native:
        # The private link never enters command arguments, output or the environment.
        result = sp.run([native, "--ignored", "restored_server_with_native_pinning"],
                        input=json.dumps([address, accepted]).encode(), capture_output=True,
                        env=env, cwd=root, timeout=60)
        assert result.returncode == 0 and b"1 passed" in result.stdout, "native pin check failed"
        print("Native transport accepted verified identity" if accepted else
              "Native transport refused changed identity", flush=True)


def status(address, token, expected=200):
    # Only the trusted terminal supplies the pin. Verify the actual peer before sending HTTP.
    cert = ssl.get_server_certificate(("127.0.0.1", port))
    ctx = ssl.create_default_context(cadata=cert)
    ctx.verify_flags &= ~getattr(ssl, "VERIFY_X509_STRICT", 0)
    with socket.create_connection(("127.0.0.1", port), timeout=10) as raw:
        with ctx.wrap_socket(raw, server_hostname="home.test") as peer:
            public = sp.check_output(["openssl", "x509", "-inform", "DER", "-pubkey", "-noout"],
                                     input=peer.getpeercert(binary_form=True))
            spki = sp.check_output(["openssl", "pkey", "-pubin", "-outform", "DER"], input=public)
            if hashlib.sha256(spki).hexdigest() != address.split("?pin=")[1]:
                raise ConnectionRefusedError("The Server identity changed")
            secret = address.split("#")[1].split("?")[0]
            peer.sendall((f"GET /api/v1/backups HTTP/1.1\r\nHost: home.test:{port}\r\n"
                          f"Bittery-Door: {secret}\r\nAuthorization: Bearer {token}\r\n"
                          "Connection: close\r\n\r\n").encode())
            header, data = peer.makefile("rb").read().split(b"\r\n\r\n", 1)
            assert int(header.split()[1]) == expected, header.split()[1]
            return json.loads(data)


def next_day(source, changed, correction=False):
    # Advance only this job's saved schedule. No host clock changes or special Server modes.
    stop()
    settings = source / "backup.json"
    plan = json.loads(settings.read_text())
    plan["scheduled"][-1]["at"] += 315360000 if correction else -86401
    plan["checked"] += 315360000 if correction else -86401
    settings.write_text(json.dumps(plan))
    before = len(list(drive.glob("bittery-daily-*.bittery")))
    start(source)
    for _ in range(1200):
        if json.loads(settings.read_text())["checked"] != plan["checked"]:
            break
        time.sleep(.1)
    else:
        raise AssertionError("Scheduled check did not run")
    assert len(list(drive.glob("bittery-daily-*.bittery"))) == before + int(changed)


def safety_checks(source, key, backup):
    import shlex
    original = env.copy()

    def rollback(case, fresh):
        env["BITTERY_DATA_DIR"] = str(case)
        previous = None if fresh else (case / "secrets.env").read_bytes()
        command("restore", backup, "--yes", "--key-stdin", key=key)
        command("address", refused=True)
        # A real transaction error after the SQL in a valid authenticated backup.
        wrapper = root / "psql"
        wrapper.write_text(f'#!/bin/sh\nexec {shlex.quote(str(pg / "psql"))} "$@" --command "SELECT 1 / 0"\n')
        wrapper.chmod(0o700)
        env["PATH"] = str(root) + ":" + original["PATH"]
        try:
            start(case)
        except AssertionError as error:
            assert "startup failed" in str(error)
        else:
            raise AssertionError("Server served after a failed restore")
        finally:
            wrapper.unlink()
        assert (case / "restore" / "database.sql").is_file()
        if not fresh:
            assert (case / "secrets.env").read_bytes() == previous
        start(case)
        assert sql("SELECT encrypted_data FROM item") == "synthetic-data"
        stop()
        env.update(original)

    def inconsistent(case):
        settings = case / "backup.json"
        saved = settings.read_bytes()
        plan = json.loads(saved)
        plan["protection"]["authentication"][0] ^= 1
        plan["checked"] -= 86401
        plan["scheduled"][-1]["at"] -= 86401
        settings.write_text(json.dumps(plan))
        present = set(drive.iterdir())
        start(case)
        for _ in range(600):
            if (case / "backup-failed").exists():
                break
            time.sleep(.1)
        assert (case / "backup-failed").exists()
        command("backup", refused=True)
        stop()
        command("move", "--yes", "--key-stdin", key=key, refused=True)
        assert set(drive.iterdir()) == present and not (case / "move.ready").exists()
        settings.write_bytes(saved)

    def external(case, settings):
        env.update(settings)
        start(case)
        stop()
        for name in settings:
            del env[name]
        command("move", "--yes", "--key-stdin", key=key, refused=True)
        assert not (case / "moved").exists() and not (case / "move.ready").exists()

    def swap(case):
        wrapper = root / "pg_dump"
        wrapper.write_text(f'''#!/bin/sh
set -eu
mv {shlex.quote(str(drive))} {root}/detached
mkdir {shlex.quote(str(drive))}
exec {shlex.quote(str(pg / 'pg_dump'))} "$@"
''')
        wrapper.chmod(0o700)
        env["PATH"] = str(root) + ":" + original["PATH"]
        try:
            command("move", "--yes", "--key-stdin", key=key, refused=True)
            assert (root / "detached").exists() and not any(drive.iterdir())
            assert not (case / "moved").exists()
        finally:
            wrapper.unlink()

    # Reuse the isolated probe cluster across the two failure points.
    rollback(root / "probe", True)
    rollback(root / "probe", False)
    print("Verified stopped SQL rollback and retry on new and existing installations", flush=True)
    inconsistent(source)
    external(source, {"JWT_SECRET": "A" * 64})
    external(source, {
        "BITTERY_STORAGE_ENDPOINT": "https://127.0.0.1:57219",
        "BITTERY_STORAGE_BUCKET": "example",
        "BITTERY_STORAGE_ACCESS_KEY_ID": "synthetic",
        "BITTERY_STORAGE_SECRET_ACCESS_KEY": "synthetic",
    })
    start(source)
    stop()
    swap(source)
    drive.rmdir()
    (root / "detached").rename(drive)
    env.update(original)
    print("Verified rollback and retry, configuration integrity, external coverage and drive replacement", flush=True)


def replaced_during_restore(move, backup, key):
    # A synced folder replaces the pathname after the decryptor has opened
    # the move. Never consume the unrelated file or serve the first identity.
    probe = root / "swapped"
    alternate = move.with_suffix(".incoming")
    alternate.write_bytes(backup.read_bytes())
    original = move.with_suffix(".original")
    with sp.Popen([binary, "restore", move, "--move", "--yes", "--key-stdin"],
                  env={**env, "BITTERY_DATA_DIR": str(probe)}, cwd=root,
                  stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.PIPE) as restore:
        restore.stdin.write(key)
        restore.stdin.flush()
        while restore.poll() is None:
            if any((probe / "unfinished").glob("restore-*/whole.tar")):
                move.rename(original)
                alternate.rename(move)
                break
            time.sleep(.001)
        out, err = restore.communicate(timeout=120)
        assert original.exists(), "The file must be replaced while decrypting"
        assert restore.returncode != 0 and key.strip() not in out + err
        assert move.read_bytes() == backup.read_bytes()
        assert not (probe / "restore").exists()
        original.replace(move)


def exercise():
    source = root / "source"
    start(source)
    address = command("address")
    assert "?pin=" in address
    # A restore owns this lock while replacing both the door and the direct HTTPS key.
    with (source / "work.lock").open() as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        with sp.Popen([binary, "address"], env=env, cwd=root,
                      stdout=sp.PIPE, stderr=sp.PIPE) as reader:
            try:
                reader.communicate(timeout=.5)
                raise AssertionError("Pairing address read during restore")
            except sp.TimeoutExpired:
                fcntl.flock(lock, fcntl.LOCK_UN)
            assert reader.communicate(timeout=10)[0].decode().strip() == address
    native_pin(address, True)
    tls = (source / "tls-key.der").read_bytes()
    secrets = (source / "secrets.env").read_bytes()
    token = "synthetic-session-only"
    digest = hashlib.sha256(token.encode()).hexdigest()
    sql(f"""INSERT INTO "user" (id, name, email, srp_salt, srp_verifier, public_key, encrypted_private_key) VALUES
    ('a', 'Alice', 'alice@example.test', 'x', 'x', 'x', 'x');
    INSERT INTO team (id,name,owner_id,type) VALUES ('t','Test','a','organization');
    UPDATE "user" SET team_id='t';
    INSERT INTO session (id,token_hash,user_id,expires_at) VALUES ('of-alice','{digest}','a',now()+interval '1 day');
    INSERT INTO vault (id,name,created_by_id) VALUES ('v','Test','a');
    INSERT INTO item (id,vault_id,encrypted_data,encryption_iv,encrypted_by_user_id,encryption_version,last_modified_by)
        VALUES ('i','v','synthetic-data','iv','a',1,'a');
    INSERT INTO share_link (id,item_id,created_by_id,token_hash,encrypted_item_data,encryption_iv,expires_at)
        VALUES ('s','i','a','hash','data','iv',now()+interval '1 day');
    INSERT INTO team_invitation (id,team_id,email,invited_by_id,token_hash,expires_at)
        VALUES ('invite','t','test@example.test','a','hash',now()+interval '1 day')""")
    (source / "files" / "test").write_bytes(b"synthetic attachment" * 10000)
    assert not status(address, token)["enabled"]
    history = sql("SELECT id FROM sync_history")
    key = setup()
    backup = next(drive.glob("*.bittery"))
    saved = backup.read_bytes()
    assert all(value not in saved for value in (secrets, tls, b"synthetic-data", b"alice@example.test"))
    assert key.strip() not in (source / "backup.json").read_bytes()
    checked = status(address, token)
    assert checked["enabled"] and checked["lastBackup"].endswith("Z") and not checked["failed"]
    assert str(drive) not in str(checked)
    drive.rename(root / "removed")
    command("backup", refused=True)
    assert status(address, token)["failed"] and not drive.exists()
    (root / "removed").rename(drive)
    command("backup")
    assert not status(address, token)["failed"]
    for manual in drive.glob("bittery-backup-*.bittery"):
        manual.unlink()
    assert not status(address, token)["failed"]
    marker = json.loads((source / "backup.json").read_text())["marker"]
    partial = drive / (marker + ".part")
    partial.write_bytes(b"unfinished private file")
    other = drive / "somebody-else.part"
    other.write_bytes(b"keep")
    command("backup")
    assert not partial.exists() and other.read_bytes() == b"keep"
    sql("UPDATE session SET expires_at=now()+interval '2 days'")
    next_day(source, False, correction=True)
    sql("UPDATE item SET encrypted_data='first-change'")
    next_day(source, True)
    sql("UPDATE item SET encrypted_data='last-write'")
    print("Verified scheduled restart, unchanged day and one new daily backup", flush=True)
    broken = drive / "broken.bittery"
    for content in [saved[:-1], saved[:350], saved[:500] + bytes([saved[500] ^ 1]) + saved[501:]]:
        broken.write_bytes(content)
        command("restore", broken, "--key-stdin", "--yes", key=key, refused=True)
        assert not (source / "restore").exists()
        assert sql("SELECT encrypted_data FROM item") == "last-write"
    command("restore", backup, "--yes", "--key-stdin", key=b"wrong\n", refused=True)
    command("move", "--yes", "--key-stdin", key=key, refused=True)
    stop()
    print("Verified setup, lost drive, failed writes, damage, truncation and live move refusal", flush=True)

    safety_checks(source, key, backup)
    command("move", "--yes", "--key-stdin", key=b"wrong\n", refused=True)
    assert not (source / "move.ready").exists() and not (source / "moved").exists()
    # Keep the authenticated stream open long enough to replace its name.
    (source / "files" / "large").write_bytes(b"x" * (8 * 1024 * 1024))
    command("move", "--yes", "--key-stdin", key=key)
    move = next(drive.glob("*-move-*.bittery"))
    command(refused=True)
    command("address", refused=True)
    # Losing a successfully exported file cannot enable a second export.
    saved_move = move.rename(root / move.name)
    command("move", "--to", drive, "--yes", "--key-stdin", key=key, refused=True)
    assert not move.exists() and not (source / "move.ready").exists()
    # Interrupt the handoff after the source retired but before the drive received the copy.
    saved_move.rename(source / "move.ready")
    (source / "moved").unlink()
    command(refused=True)
    command("address", refused=True)
    pending = source / "move.ready"
    original = pending.read_bytes()
    pending.write_bytes(original[:-65])
    command("move", "--yes", "--key-stdin", key=key, refused=True)
    assert pending.exists() and not (source / "moved").exists()
    assert not list(drive.glob("bittery-move-*.bittery"))
    command(refused=True)
    pending.write_bytes(original)
    # A visible retirement rename may still need a directory sync. Allow
    # file reads but deny opening the directory itself for that sync.
    source.chmod(0o300)
    try:
        command("move", "--yes", "--key-stdin", key=key, refused=True)
        assert pending.exists() and not move.exists() and not (source / "moved").exists()
    finally:
        source.chmod(0o700)
    # The first drive was permanently lost after retirement. The final dump is
    # already fixed. It must remain recoverable without starting the source.
    drive.rename(root / "old-drive")
    replacement_drive = root / "new-drive"
    replacement_drive.mkdir()
    command("move", "--yes", "--key-stdin", key=key, refused=True)
    command("move", "--to", replacement_drive, "--yes", "--key-stdin", key=key)
    move = replacement_drive / move.name
    assert move.read_bytes() == original
    (root / "old-drive").rename(drive)

    # A complete or already claimed move forbids a redirect. A failed
    # publication with damaged bytes and no claim must allow a retry.
    (source / "move.ready").write_bytes(original)
    (source / "moved").unlink()
    final = root / "final-drive"
    final.mkdir()
    redirect = ("move", "--to", final, "--yes", "--key-stdin")
    command(*redirect, key=key, refused=True)
    used = move.with_suffix(".receipt.used")
    move.rename(used)
    move.write_bytes(original[:350])
    command(*redirect, key=key, refused=True)
    used.unlink()
    command(*redirect, key=key)
    move = final / move.name
    assert move.read_bytes() == original
    replaced_during_restore(move, backup, key)
    print("Verified damaged publication retry and authenticated move receipt", flush=True)
    # A surviving attachment, update folder or plan is enough to protect a volume,
    # even if it lost both PostgreSQL and the secrets file.
    for name in ("files/attachment", "backups/update-old/about.json", "backup.json"):
        occupied = root / ("occupied-" + name.split("/")[0])
        env["BITTERY_DATA_DIR"] = str(occupied)
        saved_file = occupied / name
        saved_file.parent.mkdir(parents=True)
        saved_file.write_bytes(b"keep")
        command("restore", move, "--move", "--yes", "--key-stdin", key=key, refused=True)
        assert saved_file.read_bytes() == b"keep" and not (occupied / "restore").exists()
        assert move.read_bytes() == original
    env["BITTERY_DATA_DIR"] = str(root / "new")
    command("restore", backup, "--yes", "--move", "--key-stdin", key=key, refused=True)
    command("restore", move, "--yes", "--key-stdin", key=key, refused=True)
    renamed = move.with_name("bittery-move-" + "0" * 64 + ".bittery")
    move.rename(renamed)
    command("restore", renamed, "--move", "--yes", "--key-stdin", key=key, refused=True)
    assert renamed.read_bytes() == original and not (root / "new" / "restore").exists()
    renamed.rename(move)
    command("restore", move, "--move", "--yes", "--key-stdin", key=key)
    assert not move.exists()
    command("restore", backup, "--yes", "--key-stdin", key=key, refused=True)
    # Simulate interruption just before the drive rename. The new Server must finish
    # consuming its own handoff before it can serve the preserved identity.
    staged = root / "new" / "restore"
    receipt = move.with_suffix("." + (staged / "id").read_text() + ".used")
    receipt.rename(move)
    (staged / "claim").write_text(json.dumps([str(move), hashlib.sha256(move.read_bytes()).hexdigest()]))
    start(root / "new")
    assert receipt.exists() and not move.exists()
    assert sql("SELECT id FROM sync_history") == history
    new = command("address")
    assert new.split("#")[1] == address.split("#")[1]
    native_pin(new.split("#")[0] + "#" + address.split("#")[1], True)
    assert sql("SELECT encrypted_data FROM item") == "last-write"
    assert not status(new, token)["enabled"]
    # Sync can recreate a consumed filename beside its receipt.
    move.write_bytes(original)
    another = root / "second-destination"
    env["BITTERY_DATA_DIR"] = str(another)
    command("restore", move, "--move", "--yes", "--key-stdin", key=key, refused=True)
    assert not (another / "restore").exists()
    assert receipt.read_bytes() == move.read_bytes() == original
    move.rename(renamed)
    command("restore", renamed, "--move", "--yes", "--key-stdin", key=key, refused=True)
    assert not (another / "restore").exists() and renamed.read_bytes() == original
    renamed.unlink()
    stop()
    # A source interrupted between completing its copy and writing the retirement
    # marker must see the destination's receipt, never issue a second live move.
    env["BITTERY_DATA_DIR"] = str(source)
    (source / "move.ready").write_bytes(receipt.read_bytes())
    (source / "moved").unlink()
    assert "already claimed" in command("move", "--yes", "--key-stdin", key=key)
    assert receipt.exists() and not move.exists() and (source / "moved").exists()
    command(refused=True)
    print("Verified final write, source retirement, pin, door, Session and consumed move", flush=True)

    # A new computer after loss. Restore with just the USB folder and the paper key.
    lost = root / "lost"
    env["BITTERY_DATA_DIR"] = str(lost)
    command("restore", backup, "--yes", "--key-stdin", key=key)
    assert not (lost / "restore" / "secrets.env").exists()
    assert not (lost / "restore" / "tls-key.der").exists()
    command("restore", backup, "--yes", "--key-stdin", key=key, refused=True)
    # Restart after staging and marking the start of the transaction, before it committed.
    (lost / "restore" / "has-begun").touch()
    start(lost)
    assert sql("SELECT id FROM sync_history") != history
    assert sql("SELECT encrypted_data FROM item") == "synthetic-data"
    assert (lost / "files" / "test").read_bytes() == b"synthetic attachment" * 10000
    assert (lost / "tls-key.der").read_bytes() != tls
    assert (lost / "secrets.env").read_bytes() != secrets
    print("Verified recovery on an empty computer", flush=True)

    # Separately replace an existing, potentially compromised installation, while running.
    previous = command("address")
    sql(f"INSERT INTO session (id,token_hash,user_id,expires_at) VALUES ('of-alice','{digest}','a',now()+interval '1 day')")
    command("restore", backup, "--yes", "--key-stdin", key=key)
    for _ in range(600):
        try:
            with socket.create_connection(("127.0.0.1", port), timeout=1):
                break
        except OSError:
            time.sleep(.1)
    replacement = command("address")
    assert previous.split("?pin=")[1] != replacement.split("?pin=")[1]
    assert previous.split("#")[1].split("?")[0] != replacement.split("#")[1].split("?")[0]
    assert sql("SELECT count(*) FROM session") == "0"
    assert sql("SELECT count(*) FROM team_invitation") == "0"
    assert sql("SELECT status FROM share_link") == "revoked"
    try:
        status(previous, token)
    except ConnectionRefusedError:
        pass
    else:
        raise AssertionError("An unverified replacement received a request")
    native_pin(previous, False)
    native_pin(replacement, True)
    status(replacement, token, 401)

    # Roll back a private update folder made before the incident. Its old door and
    # signing secret must never come back, even if they are intact in the snapshot.
    current = (lost / "secrets.env").read_bytes()
    sql("""INSERT INTO verification_code (id,purpose,email,code_hash,expires_at)
            VALUES ('code','recovery','alice@example.test','hash',now()+interval '1 day');
        INSERT INTO team_invitation (id,team_id,email,invited_by_id,token_hash,expires_at)
            VALUES ('invite','t','test@example.test','a','hash',now()+interval '1 day');
        UPDATE share_link SET status='active', ended_at=NULL, token_hash='hash',
            encrypted_item_data='data', encryption_iv='iv'""")
    private = lost / "backups" / "update-previous"
    private.mkdir()
    socket_dir = Path((Path(env["BITTERY_DATA_DIR"]) / "postgres" / "postmaster.pid").read_text().splitlines()[4])
    sp.run([pg / "pg_dump", "--no-owner", "--no-privileges", "-h", socket_dir,
            "-U", "bittery", "-d", "postgres", "-f", private / "database.sql"],
           env=env, cwd=root, check=True)
    (private / "secrets.env").write_bytes(secrets)
    contents = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in private.iterdir()}
    def made_with(database):
        (private / "about.json").write_text(json.dumps({"purpose": "Update", "release": "0.6.0",
            "database": database, "has_files": True, "contents": contents}))
    before_rollback = sql("SELECT id FROM sync_history")
    # The first release turned passwords into keys in another way. Its accounts must not replace those that open.
    made_with(20261226000000)
    command("restore", private, "--yes", refused=True)
    assert not (lost / "restore").exists() and sql("SELECT id FROM sync_history") == before_rollback
    made_with(int(sql("SELECT max(version) FROM _sqlx_migrations")))
    command("restore", private, "--yes")
    assert sql("SELECT id FROM sync_history") != before_rollback
    assert (lost / "secrets.env").read_bytes() == current and current != secrets
    assert command("address") == replacement
    assert sql("SELECT count(*) FROM verification_code") == "0"
    assert sql("SELECT count(*) FROM team_invitation") == "0"
    assert sql("SELECT status FROM share_link") == "revoked"
    stop()
    assert key.strip() not in log.read_bytes()
    print("Verified compromise recovery, revoked grants and no backup key in logs", flush=True)


with tempfile.TemporaryDirectory(prefix="b217-", dir="/tmp") as work:
    root = Path(work)
    drive = root / "USB backups"
    drive.mkdir()
    log = root / "server.log"
    env = {"PATH": f"{pg}:/usr/bin:/bin", "HOST": "127.0.0.1", "TMPDIR": work}
    try:
        exercise()
    finally:
        stop()
