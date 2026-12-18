#!/usr/bin/env bash
# Made-up cards for the Screens check, written before the first start (tools/screens-before.sh runs this with
# PLENTY_PKG set), so the wallet, its chips and groups, Coming up and a card's page are pictured (before 0.22.0 the
# check only ever saw an empty wallet: the alignment findings, 17 Dec 2026). The same shape as tools/looks.py's seed,
# in 0.20.4's wallet.json, which the app reads as it is. Nobody real: made-up names and numbers only.
set -euo pipefail
pkg="${PLENTY_PKG:?the package of the app}"
tmp="$(mktemp)"
python3 - "$tmp" <<'PY'
import json, sys, time
now = int(time.time() * 1000)
hour = 3600 * 1000
def card(i, **kw):
    base = {"id": f"screens-{i}", "kind": "card", "name": "Card", "number": "", "format": "NONE", "shown": "",
            "colour": "#2F7D4A", "group": "", "note": "", "balance": "", "unit": "", "starred": False,
            "archived": False, "front": "", "back": "", "pass": "", "where": "", "made": now - i * 1000,
            "frontFile": "", "backFile": "", "passFile": "", "used": 0, "uses": 10 - i, "share": "private",
            "local": False, "owner": "", "rev": 0, "dirty": True, "deleted": False}
    base.update(kw)
    return base
cards = [
    card(1, name="FreshMart Rewards", number="9300601482214", format="EAN_13", balance="1240", unit="points",
         group="Shopping", colour="#1F5FAF", starred=True),
    card(2, kind="pass", name="Flight TSV to BNE", number="M1SAMPLE/SAM EQF4ZT TSVBNEQF 0717 338Y012A0021 100",
         format="PDF_417", shown="QF717 · Seat 12A", when=now + 3 * hour, where="Gate 4", group="Tickets",
         colour="#E2513B"),
    card(3, name="Hardware gift card", number="6280001234567890", format="CODE_128", balance="50.00", unit="AUD",
         group="Shopping", colour="#0F6B3A", expiry=now + 20 * 24 * hour),
    card(4, name="Library card", number="LIB-0042-7781-2290", format="CODE_128", colour="#7A3E9D"),
    card(5, name="Gym membership", number="0042 7781", format="NONE", colour="#2B6A72"),
]
with open(sys.argv[1], "w") as f:
    json.dump(cards, f)
PY
adb shell am force-stop "$pkg"
adb push "$tmp" /data/local/tmp/screens-wallet.json >/dev/null
adb shell chmod 644 /data/local/tmp/screens-wallet.json
adb shell "run-as $pkg sh -c 'mkdir -p files && cp /data/local/tmp/screens-wallet.json files/wallet.json'"
adb shell rm -f /data/local/tmp/screens-wallet.json
rm -f "$tmp"
adb shell "run-as $pkg cat files/wallet.json" | grep -q "screens-5" || { echo "sample cards: not written"; exit 1; }
echo "sample cards written"
