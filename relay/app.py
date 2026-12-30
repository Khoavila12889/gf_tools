"""Golden Farm QR relay. Run behind HTTPS with a dedicated origin."""
import hashlib
import hmac
import http.client
import json
import os
import re
import secrets
import sqlite3
import time
from contextlib import closing

from flask import Flask, jsonify, render_template, request

HOSTS = {"telegram": "api.telegram.org", "zalo": "bot-api.zaloplatforms.com"}
LABELS = {"telegram": "Telegram", "zalo": "Zalo", "both": "Telegram + Zalo"}
PHASES = {
    "TIN NHẮN THỬ": ("test", "Đã kết nối thông báo"),
    "BẮT ĐẦU CÀI WINDOWS": ("start", "Bắt đầu cài Windows"),
    "CÀI WINDOWS XONG": ("result", "Đã cài Windows xong"),
    "CÀI WINDOWS LỖI": ("result", "Cài Windows gặp lỗi"),
    "ĐÃ LÊN DESKTOP &": ("desktop", "Đã vào Desktop và hoàn tất thiết lập"),
    "ĐÃ LÊN DESKTOP (": ("desktop", "Đã vào Desktop, một số ứng dụng bị lỗi"),
}


def deliver(channel, token, chat, text):
    conn = http.client.HTTPSConnection(HOSTS[channel], timeout=3)
    try:
        body = json.dumps({"chat_id": chat, "text": text}).encode()
        conn.request("POST", f"/bot{token}/sendMessage", body, {"Content-Type": "application/json"})
        response = conn.getresponse()
        return response.status == 200 and json.loads(response.read(65536)).get("ok") is True
    except (OSError, ValueError, AttributeError, http.client.HTTPException):
        return False
    finally:
        conn.close()


def create_app(config=None, send=deliver):
    env = os.environ if config is None else config
    password = env.get("GF_APPROVAL_KEY", "").encode()
    db = env.get("GF_DB", "gf-relay.sqlite3")
    bots = {}
    for key in HOSTS:
        token = env.get(key.upper() + "_BOT_TOKEN", "").strip()
        chat = env.get(key.upper() + "_CHAT_ID", "").strip()
        if token and chat:
            bots[key] = (token, chat)
    if len(password) < 16 or not bots:
        raise RuntimeError("Set GF_APPROVAL_KEY (16+ bytes) and at least one bot and chat ID")
    channels = list(bots) + (["both"] if len(bots) == 2 else [])
    app = Flask(__name__)
    app.config["MAX_CONTENT_LENGTH"] = 16384

    def connect():
        c = sqlite3.connect(db, timeout=3)
        c.row_factory = sqlite3.Row
        c.execute("PRAGMA foreign_keys=ON")
        return closing(c)

    with connect() as c:
        c.executescript("""
            CREATE TABLE IF NOT EXISTS sessions(
                id TEXT PRIMARY KEY, ticket TEXT UNIQUE NOT NULL, machine TEXT NOT NULL,
                expires INTEGER NOT NULL, channel TEXT, attempts INTEGER DEFAULT 0);
            CREATE TABLE IF NOT EXISTS sent(
                session TEXT REFERENCES sessions(id) ON DELETE CASCADE,
                phase TEXT, channel TEXT, PRIMARY KEY(session,phase,channel));
        """)

    @app.after_request
    def headers(response):
        response.headers.update({"Cache-Control": "no-store", "Referrer-Policy": "no-referrer",
            "X-Content-Type-Options": "nosniff",
            "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'; form-action 'self'; frame-ancestors 'none'"})
        return response

    def error(msg, status=400):
        return jsonify(ok=False, error=msg), status

    def field(key):
        obj = request.get_json(silent=True)
        value = obj.get(key) if isinstance(obj, dict) else None
        return value if isinstance(value, str) else ""

    def digest(value):
        return hashlib.sha256(value.encode()).hexdigest()

    @app.post("/pair-create")
    def create():
        name = field("machine")
        if not re.fullmatch(r"[\w.-]{1,63}", name):
            return error("Tên máy không hợp lệ")
        sid, ticket = secrets.token_urlsafe(18), secrets.token_urlsafe(32)
        now = int(time.time())
        with connect() as c, c:
            c.execute("DELETE FROM sessions WHERE expires<=?", (now,))
            if c.execute("SELECT count(*) FROM sessions").fetchone()[0] >= 2000:
                return error("Máy chủ đang bận", 429)
            c.execute("INSERT INTO sessions(id,ticket,machine,expires) VALUES(?,?,?,?)",
                      (sid, digest(ticket), name, now + 300))
        return jsonify(ok=True, id=sid, ticket=ticket)

    @app.route("/pair/<sid>", methods=["GET", "POST"])
    def pair(sid):
        now = int(time.time())
        with connect() as c, c:
            if request.method == "POST":
                c.execute("BEGIN IMMEDIATE")
            row = c.execute("SELECT * FROM sessions WHERE id=? AND channel IS NULL AND expires>? AND attempts<5",
                            (sid, now)).fetchone()
            if not row:
                return render_template("pair.html", message="QR đã dùng, hết hạn hoặc bị khóa. Hãy tạo mã mới."), 410
            def form(warn=""):
                return render_template("pair.html", machine=row["machine"], code=sid[:6],
                                       channels=channels, labels=LABELS, warn=warn)
            if request.method == "GET":
                return form()
            if not hmac.compare_digest(request.form.get("key", "").encode(), password):
                c.execute("UPDATE sessions SET attempts=attempts+1 WHERE id=?", (sid,))
                return form("Sai mã xác nhận. Sau 5 lần sai, hãy tạo QR mới."), 403
            channel = request.form.get("channel")
            if channel not in channels:
                return form("Chọn kênh đã cấu hình."), 400
            c.execute("UPDATE sessions SET channel=?, expires=? WHERE id=?", (channel, now+43200, sid))
        return render_template("pair.html", message=f"Đã liên kết {LABELS[channel]} cho {row['machine']}. Bạn có thể đóng trang.")

    @app.post("/pair-poll")
    def poll():
        with connect() as c:
            row = c.execute("SELECT channel FROM sessions WHERE id=? AND ticket=? AND expires>?",
                            (field("id"), digest(field("ticket")), time.time())).fetchone()
        if not row:
            return error("Phiên không hợp lệ hoặc đã hết hạn", 410)
        return jsonify(ok=True, channel=row["channel"] or "pending")

    @app.post("/notify-once")
    def notify():
        text = field("text")
        phase = next((v for k,v in PHASES.items() if text.startswith(k)), None)
        if not phase:
            return error("Trạng thái không hợp lệ")
        kind, label = phase
        with connect() as c:
            row = c.execute("SELECT * FROM sessions WHERE ticket=? AND channel IS NOT NULL AND expires>?",
                            (digest(field("token")), time.time())).fetchone()
        if not row:
            return error("Phiên chưa duyệt hoặc đã hết hạn", 403)
        targets = HOSTS if row["channel"] == "both" else [row["channel"]]
        failed = []
        for target in targets:
            args = (row["id"], kind, target)
            with connect() as c, c:
                if not c.execute("INSERT OR IGNORE INTO sent VALUES(?,?,?)", args).rowcount:
                    continue
            # Only forward known status labels. Never forward client-supplied text or credentials.
            message = f"Golden Farm • {row['machine']} • {row['id'][:6]}\n{label}"
            if target not in bots or not send(target, *bots[target], message):
                failed.append(LABELS[target])
                with connect() as c, c:
                    c.execute("DELETE FROM sent WHERE session=? AND phase=? AND channel=?", args)
        if failed:
            return error("Gửi thất bại qua " + ", ".join(failed), 502)
        return jsonify(ok=True)

    return app
