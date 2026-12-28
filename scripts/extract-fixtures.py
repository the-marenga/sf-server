#!/usr/bin/env python3
"""Extract minimal sanitized official response fixtures from a HAR archive."""
import base64, glob, json, re, sys
from pathlib import Path

ENTRIES = {
    "account_check": 261,
    "account_create": 265,
    "account_login": 267,
    "helpshift": 269,
    "player_hof": 291,
    "group_hof": 293,
    "poll": 295,
    "getserverversion": 233,
    "twitch_token": 238,
}

def main():
    har_path = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(glob.glob("sfgame.net_Archive*.har")[0])
    out = Path(__file__).resolve().parent.parent / "fixtures" / "client-32.700"
    out.mkdir(parents=True, exist_ok=True)
    har = json.loads(har_path.read_text())
    entries = har["log"]["entries"]
    def body(i):
        c = entries[i]["response"]["content"]
        if c.get("encoding") == "base64":
            return base64.b64decode(c["text"]).decode("utf-8", "replace")
        return c.get("text", "")
    def clean(s):
        s = re.sub(r"(?<=sessionid:)[^&]+", "0" * 32, s)
        s = re.sub(r"(?<=cryptoid:)0-[A-Za-z0-9]+", "0-" + "0" * 14, s)
        s = re.sub(r"(?<=cryptokey:)[A-Za-z0-9]+", "0" * 16, s)
        s = re.sub(r"(?<=tracking\.s:)[^&]+", "signup", s)
        return s
    for name, idx in ENTRIES.items():
        text = clean(body(idx))
        if name == "group_hof":
            parts = text.split("&")
            for j, p in enumerate(parts):
                if p.startswith("ranklistgroup.r:"):
                    rows = [x for x in p.split(":", 1)[1].split(";") if x]
                    parts[j] = "ranklistgroup.r:" + ";".join(rows[:3] + [""])
            text = "&".join(parts)
        (out / f"{name}.txt").write_text(text)
        print(name, len(text))

if __name__ == "__main__":
    main()
