"""End-to-end test of imap-mailbox-api against a throwaway IMAP server.

Usage: e2e.py <server-binary> <ca.crt> <imap-port>

Seeds the mailbox with four messages, starts the API server and checks
every route. Run through run.sh, which provides the IMAP server.
"""

import imaplib
import json
import os
import signal
import ssl
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from email.header import Header
from email.mime.application import MIMEApplication
from email.mime.multipart import MIMEMultipart
from email.mime.text import MIMEText

USER = "test"
PASSWORD = "test-password"
API_KEY = "e2e-" + "k" * 40
LISTEN = "127.0.0.1:18642"
JAPANESE = "日本語"
JAPANESE_MUTF7 = "&ZeVnLIqe-"
JAPANESE_QUERY = urllib.parse.quote(JAPANESE)

failures = []


def check(condition, label):
    print(("ok   " if condition else "FAIL ") + label)
    if not condition:
        failures.append(label)


def mails():
    plain = MIMEText("Hello from the first message.\n", "plain", "us-ascii")
    plain["Subject"] = "First"
    plain["From"] = "Alice <alice@example.com>"

    japanese = MIMEText("本文です。\n", "plain", "iso-2022-jp")
    japanese["Subject"] = Header("こんにちは", "iso-2022-jp")
    japanese["From"] = (
        Header("山田", "iso-2022-jp").encode() + " <yamada@example.jp>"
    )

    html = MIMEText(
        "<html><body><p>Only <b>HTML</b> here.</p></body></html>",
        "html",
        "utf-8",
    )
    html["Subject"] = "HTML only"
    html["From"] = "news@example.com"

    mixed = MIMEMultipart()
    mixed.attach(MIMEText("See the attachment.\n", "plain", "utf-8"))
    pdf = MIMEApplication(b"%PDF-1.4 test", Name="report.pdf")
    pdf["Content-Disposition"] = 'attachment; filename="report.pdf"'
    mixed.attach(pdf)
    mixed["Subject"] = "With attachment"
    mixed["From"] = "bob@example.com"

    for i, mail in enumerate([plain, japanese, html, mixed], start=1):
        mail["To"] = "test@example.com"
        mail["Date"] = f"Sun, 06 Dec 2026 0{i}:00:00 +0900"
        yield mail.as_bytes()


def seed(port, context):
    deadline = time.monotonic() + 30
    while True:
        try:
            imap = imaplib.IMAP4_SSL("localhost", port, ssl_context=context)
            break
        except OSError:
            if time.monotonic() > deadline:
                raise
            time.sleep(0.5)
    imap.login(USER, PASSWORD)
    imap.create("Archive")
    imap.create(JAPANESE_MUTF7)
    for raw in mails():
        imap.append("INBOX", "", None, raw)
    imap.logout()


def call(method, path, body=None, token=API_KEY):
    data = json.dumps(body).encode() if body is not None else None
    request = urllib.request.Request(
        f"http://{LISTEN}{path}", data=data, method=method
    )
    if token is not None:
        request.add_header("Authorization", f"Bearer {token}")
    if data is not None:
        request.add_header("Content-Type", "application/json")
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            raw = response.read()
            status = response.status
    except urllib.error.HTTPError as error:
        raw = error.read()
        status = error.code
    try:
        return status, json.loads(raw)
    except ValueError:
        return status, raw.decode()


def start_server(binary, ca_file, port):
    env = {
        "PATH": os.environ.get("PATH", ""),
        "LISTEN_ADDR": LISTEN,
        "API_KEY": API_KEY,
        "IMAP_HOST": "localhost",
        "IMAP_PORT": str(port),
        "IMAP_CA_FILE": ca_file,
        "ACCOUNTS": "test",
        "IMAP_USER_TEST": USER,
        "IMAP_PASSWORD_TEST": PASSWORD,
    }
    server = subprocess.Popen(
        [binary], env=env, stderr=subprocess.PIPE, text=True
    )
    deadline = time.monotonic() + 10
    while time.monotonic() < deadline:
        try:
            if call("GET", "/healthz", token=None)[0] == 200:
                return server
        except OSError:
            time.sleep(0.2)
    server.kill()
    raise SystemExit("server did not start")


def unread(folder="INBOX"):
    _, body = call("GET", f"/accounts/test/counts?folders={folder}")
    return body["counts"][0]["unread"]


def uids(body):
    return [m["uid"] for m in body["messages"]]


def run_checks():
    base = "/accounts/test"

    check(call("GET", "/accounts", token=None)[0] == 401, "no token: 401")
    check(call("GET", "/accounts", token="x" * 44)[0] == 401, "bad token: 401")
    check(call("GET", "/accounts")[1] == {"accounts": ["test"]}, "accounts")
    check(call("GET", "/accounts/nope/folders")[0] == 404, "unknown account")

    _, body = call("GET", f"{base}/folders")
    names = {f["name"] for f in body["folders"]}
    check({"INBOX", "Archive", JAPANESE} <= names, f"folders {names}")
    roles = {f["name"]: f["special_use"] for f in body["folders"]}
    check(roles.get("Trash") == "trash", f"special_use {roles}")

    _, body = call("GET", f"{base}/counts?folders=INBOX")
    check(
        body["counts"] == [{"folder": "INBOX", "total": 4, "unread": 4}],
        f"counts {body}",
    )
    _, body = call("GET", f"{base}/counts")
    check(len(body["counts"]) == len(names), "counts of every folder")

    _, body = call("GET", f"{base}/messages?limit=2")
    check(uids(body) == [4, 3], f"newest two {uids(body)}")
    check(body["uid_validity"] is not None, "uid_validity")
    _, body = call("GET", f"{base}/messages?before_uid=3&limit=10")
    check(uids(body) == [2, 1], f"before_uid {uids(body)}")
    first = body["messages"][1]
    check(first["subject"] == "First", "subject")
    check(
        first["from"] == {"name": "Alice", "address": "alice@example.com"},
        f"from {first['from']}",
    )
    check(first["date"] == "2026-12-06T01:00:00+09:00", f"date {first['date']}")
    check(first["unread"] and not first["flagged"], "flags in list")
    japanese = body["messages"][0]
    check(japanese["subject"] == "こんにちは", "ISO-2022-JP subject")
    check(japanese["from"]["name"] == "山田", "ISO-2022-JP sender name")

    _, body = call("GET", f"{base}/messages/since?since_uid=2")
    check(uids(body) == [3, 4], f"since 2 {uids(body)}")
    _, body = call("GET", f"{base}/messages/since?since_uid=4")
    check(uids(body) == [], f"since the newest {uids(body)}")
    status, _ = call("GET", f"{base}/messages/since")
    check(status == 400, "since without since_uid: 400")

    _, body = call("GET", f"{base}/messages/2")
    check(body["text"].strip() == "本文です。", f"ISO-2022-JP body {body['text']!r}")
    check("html" not in body, "no html unless asked")
    check(unread() == 4, "reading does not mark as read")

    _, body = call("GET", f"{base}/messages/3")
    check("Only HTML here." in body["text"], f"html to text {body['text']!r}")
    _, body = call("GET", f"{base}/messages/3?html=true")
    check("<b>HTML</b>" in body.get("html", ""), "html=true")

    _, body = call("GET", f"{base}/messages/4")
    check(
        body["attachments"]
        == [
            {
                "filename": "report.pdf",
                "content_type": "application/octet-stream",
                "size": 13,
            }
        ],
        f"attachments {body['attachments']}",
    )
    check(call("GET", f"{base}/messages/99")[0] == 404, "unknown uid: 404")
    status, _ = call("GET", f"{base}/messages?folder=Nope")
    check(status == 502, "unknown folder: 502")

    check(call("POST", f"{base}/messages/1/seen")[0] == 200, "seen")
    check(unread() == 3, "seen lowers unread")
    check(call("POST", f"{base}/messages/99/seen")[0] == 404, "seen: 404")

    flag = f"{base}/messages/2/flagged"
    check(call("POST", flag, {"flagged": True})[0] == 200, "flag")
    _, body = call("GET", f"{base}/messages?flagged_only=true")
    check(uids(body) == [2], f"flagged_only {uids(body)}")
    check(call("POST", flag, {"flagged": False})[0] == 200, "unflag")
    _, body = call("GET", f"{base}/messages?flagged_only=true")
    check(uids(body) == [], "unflagged")
    check(call("POST", flag, {})[0] == 422, "flagged without body: 422")

    move = f"{base}/messages/3/move"
    status, _ = call("POST", move, {"to": "INBOX"})
    check(status == 400, "move to the same folder: 400")
    check(call("POST", move, {"to": JAPANESE})[0] == 200, "move")
    _, body = call("GET", f"{base}/counts?folders=INBOX,{JAPANESE_QUERY}")
    totals = {c["folder"]: c["total"] for c in body["counts"]}
    check(totals == {"INBOX": 3, JAPANESE: 1}, f"after move {totals}")
    _, body = call("GET", f"{base}/messages?folder={JAPANESE_QUERY}")
    subjects = [m["subject"] for m in body["messages"]]
    check(subjects == ["HTML only"], f"moved message {subjects}")
    check(call("POST", move, {"to": JAPANESE})[0] == 404, "moved away: 404")


def main():
    binary, ca_file, port = sys.argv[1], sys.argv[2], int(sys.argv[3])
    context = ssl.create_default_context(cafile=ca_file)
    seed(port, context)
    server = start_server(binary, ca_file, port)
    try:
        run_checks()
    finally:
        server.send_signal(signal.SIGTERM)
        try:
            code = server.wait(timeout=10)
        except subprocess.TimeoutExpired:
            server.kill()
            code = None
        log = server.stderr.read()
    check(code == 0, f"stops on SIGTERM (exit {code})")
    check(API_KEY not in log and PASSWORD not in log, "no secrets in log")
    print(f"--- server log ({len(log.splitlines())} lines), last 3:")
    print("\n".join(log.splitlines()[-3:]))
    if failures:
        raise SystemExit(f"{len(failures)} check(s) failed")
    print("all checks passed")


if __name__ == "__main__":
    main()
