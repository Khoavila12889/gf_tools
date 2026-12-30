import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch
from app import create_app


class RelayTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.out = []
        self.fail = set()
        self.key = "local-test-approval-123"
        config = dict(GF_APPROVAL_KEY=self.key, GF_DB=str(Path(directory.name)/"test.db"),
                      TELEGRAM_BOT_TOKEN="dummy-t", TELEGRAM_CHAT_ID="11",
                      ZALO_BOT_TOKEN="dummy-z", ZALO_CHAT_ID="22")
        self.client = create_app(config, self.send).test_client()
        self.session = self.client.post("/pair-create", json={"machine": "PC-22"}).json
        self.path = "/pair/" + self.session["id"]

    def send(self, channel, token, chat, message):
        self.out.append((channel, chat, message))
        return channel not in self.fail

    def approve(self, channel="both", key=None):
        return self.client.post(self.path, data={"channel":channel,"key":key or self.key})

    def notify(self, text="BẮT ĐẦU CÀI WINDOWS"):
        return self.client.post("/notify-once", json={"token":self.session["ticket"],"text":text})

    def test_pair(self):
        page = self.client.get(self.path).get_data(as_text=True)
        self.assertIn("PC-22", page)
        for private in [self.session["ticket"], "dummy-t", "dummy-z", self.key]:
            self.assertNotIn(private, page)
        self.assertEqual(self.notify().status_code, 403)
        self.assertEqual(self.client.post("/pair-poll",json={"id":self.session["id"]}).status_code,410)
        self.assertEqual(self.approve(key="invalid").status_code,403)
        self.assertEqual(self.approve().status_code,200)
        self.assertEqual(self.approve().status_code,410)
        self.assertEqual(self.client.post("/pair-poll",json=self.session).json, {"ok":True,"channel":"both"})
        for phase in ("TIN NHẮN THỬ", "BẮT ĐẦU CÀI WINDOWS", "CÀI WINDOWS XONG", "ĐÃ LÊN DESKTOP &"):
            for _ in range(2):
                self.assertEqual(self.notify(phase+"\nPRIVATE").status_code,200)
        self.assertEqual(len(self.out),8)
        self.assertNotIn("PRIVATE",str(self.out))
        self.assertEqual(self.notify("unrelated").status_code,400)

    def test_partial_retry(self):
        self.approve()
        self.fail.add("zalo")
        self.assertEqual(self.notify().status_code,502)
        self.fail.clear()
        self.assertEqual(self.notify().status_code,200)
        self.assertEqual([x[0] for x in self.out],["telegram","zalo","zalo"])

    def test_expiry(self):
        import time
        with patch("app.time.time",return_value=time.time()+301):
            self.assertEqual(self.approve().status_code,410)
        self.approve("zalo")
        self.assertEqual(self.notify("CÀI WINDOWS LỖI").status_code,200)
        self.assertEqual([x[1] for x in self.out],["22"])
        with patch("app.time.time",return_value=time.time()+43201):
            self.assertEqual(self.notify().status_code,403)

    def test_lockout(self):
        for _ in range(5):
            self.assertEqual(self.approve(key="bad").status_code,403)
        self.assertEqual(self.approve().status_code,410)

    def test_telegram(self):
        self.assertEqual(self.approve("telegram").status_code,200)
        self.assertEqual(self.notify().status_code,200)
        self.assertEqual([x[1] for x in self.out],["11"])


if __name__ == "__main__":
    unittest.main()
