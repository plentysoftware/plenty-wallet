#!/usr/bin/env python3
"""
Plenty Wallet's own look check, on top of the family's screen check (which goes through every settings page on one
phone with an empty wallet). This one fills the wallet with real-shaped cards (a loyalty card, a boarding pass, a
footy ticket, an ID card, a card with a very long name, a card with no barcode) and takes screenshots of the wallet,
each card's screen and the Add sheet:

  - on a normal phone, a small phone and a tablet;
  - with normal and large text;
  - upright and turned sideways;
  - light, and dark (true black, the default in dark mode).

It notes a crash, and anything on screen that sits under the status bar or the gesture bar, or runs off the screen
(read from the screen's layout). The screenshots are for reading by eye too.

Usage: looks.py <apk> <out dir>
"""
import json
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

APK, OUT = sys.argv[1], sys.argv[2]
PKG = "org.plentysoftware.wallet.debug"
SHOTS = os.path.join(OUT, "shots")
os.makedirs(SHOTS, exist_ok=True)
report, problems = [], []
count = [0]


def adb(*args, timeout=60, stdin=None):
    try:
        return subprocess.run(["adb", *args], capture_output=True, text=stdin is None, timeout=timeout, stdin=stdin).stdout
    except subprocess.TimeoutExpired:
        return ""


def shell(cmd, timeout=60):
    return adb("shell", cmd, timeout=timeout) or ""


def dump(again=True):
    shell("uiautomator dump /sdcard/ui.xml >/dev/null 2>&1", timeout=30)
    xml = shell("cat /sdcard/ui.xml")
    try:
        root = ET.fromstring(xml[xml.index("<?xml"):] if "<?xml" in xml else xml)
    except Exception:
        return None
    # the emulator's own "Pixel Launcher isn't responding" sometimes covers the app: Wait, and read the screen again
    if again and any("isn't responding" in (n.get("text") or "") for n in root.iter("node")):
        for n in root.iter("node"):
            if (n.get("text") or "") == "Wait":
                m = re.findall(r"\d+", n.get("bounds") or "")
                if len(m) == 4:
                    shell(f"input tap {(int(m[0]) + int(m[2])) // 2} {(int(m[1]) + int(m[3])) // 2}")
                    time.sleep(1.5)
                    return dump(again=False)
    return root


def nodes(root):
    return [] if root is None else list(root.iter("node"))


def label(n):
    return (n.get("text") or "") or (n.get("content-desc") or "")


def bounds(n):
    m = re.findall(r"\d+", n.get("bounds") or "")
    return tuple(int(x) for x in m) if len(m) == 4 else None


def find(prefix, root=None):
    root = root if root is not None else dump()
    for n in nodes(root):
        if label(n).startswith(prefix) and n.get("clickable") == "true":
            return n
    for n in nodes(root):
        if label(n).startswith(prefix):
            return n
    return None


def tap(n, top=False):
    """Taps the middle of [n], or near its top (a card in the stack is covered by the next one below its strip)."""
    b = bounds(n)
    if b:
        y = b[1] + min(50, (b[3] - b[1]) // 4) if top else (b[1] + b[3]) // 2
        shell(f"input tap {(b[0] + b[2]) // 2} {y}")
        time.sleep(2)


def back():
    shell("input keyevent KEYCODE_BACK")
    time.sleep(1.5)


def screen_size():
    out = shell("wm size")
    m = re.findall(r"(\d+)x(\d+)", out)
    w, h = (int(m[-1][0]), int(m[-1][1])) if m else (1080, 2400)
    rot = shell("dumpsys input | grep -m1 SurfaceOrientation").strip()
    if rot.endswith("1") or rot.endswith("3"):
        w, h = h, w
    return w, h



def swipe(y1, y2):
    """A swipe from y1 to y2, given on the 2400-tall phone and scaled to the screen in use: on the small phone (1280
    tall) or sideways, the phone's numbers fell off the screen and nothing scrolled, so "scrolled" pictures weren't."""
    w, h = screen_size()
    shell(f"input swipe {w * 46 // 100} {y1 * h // 2400} {w * 46 // 100} {y2 * h // 2400} 300")

def bars():
    """The status bar's and the gesture bar's heights, from the window's insets (or a sensible guess)."""
    out = shell("dumpsys window windows | grep -E 'mStableInsets|InsetsSource.*(statusBars|navigationBars)' | head -6")
    top = bottom = None
    for m in re.finditer(r"type=(statusBars|navigationBars)[^\n]*?frame=\[(\d+),(\d+)\]\[(\d+),(\d+)\]", out):
        kind, x1, y1, x2, y2 = m.group(1), *map(int, m.groups()[1:])
        if kind == "statusBars":
            top = y2 - y1
        elif y2 - y1 < 400:
            bottom = y2 - y1
    return top or 60, bottom or 48


def check_layout(where):
    """Tappable things under the status bar or the gesture bar, and text running off the screen."""
    root = dump()
    if root is None:
        return
    w, h = screen_size()
    top, bottom = bars()
    for n in nodes(root):
        if not (n.get("package") or "").startswith(PKG):
            continue
        b = bounds(n)
        if not b or b[2] - b[0] <= 0 or b[3] - b[1] <= 0:
            continue
        name = label(n) or n.get("class", "")
        if n.get("clickable") == "true":
            # a button whose middle is under a bar can't be pressed properly (scrolling lists are fine)
            cy = (b[1] + b[3]) // 2
            if cy < top and b[3] - b[1] < h // 3:
                problems.append(f"{where}: **{name}** is under the status bar")
            if cy > h - bottom and b[3] - b[1] < h // 3:
                problems.append(f"{where}: **{name}** is under the gesture bar")
        if n.get("class") == "android.widget.TextView" and (b[0] < 0 or b[2] > w + 2):
            problems.append(f"{where}: the words **{name[:60]}** run off the screen")


def shot(name):
    count[0] += 1
    slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")[:70]
    f = f"{count[0]:03d}-{slug}.png"
    with open(os.path.join(SHOTS, f), "wb") as out:
        out.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60).stdout)
    report.append(f"\n![{name}](shots/{f})  \n{name}\n")


def crashed():
    log = adb("logcat", "-d", "-b", "crash", timeout=30) or ""
    return log.strip() if PKG in log else ""


def launch():
    shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")
    time.sleep(4)


def first_open():
    for _ in range(10):
        root = dump()
        if find("Add", root) is not None and find("Let's start", root) is None:
            return
        for choice in ("Let's start", "I agree, carry on", "Start fresh", "Not now", "Got it", "Done", "OK", "Allow", "Don't allow"):
            n = find(choice, root)
            if n is not None:
                tap(n)
                break
        else:
            time.sleep(2)


def seed():
    """A wallet like a real one, written straight into the debug build's storage."""
    now = int(time.time() * 1000)
    hour = 3600 * 1000

    def card(i, **kw):
        base = {"id": f"looks-{i}", "kind": "card", "name": "Card", "number": "", "format": "NONE", "shown": "", "colour": "#2F7D4A",
                "group": "", "note": "", "balance": "", "unit": "", "starred": False, "archived": False, "front": "", "back": "", "pass": "",
                "where": "", "made": now - i * 1000, "frontFile": "", "backFile": "", "passFile": "", "used": 0, "uses": 10 - i,
                "share": "private", "local": False, "owner": "", "rev": 0, "dirty": True, "deleted": False}
        base.update(kw)
        return base

    cards = [
        card(1, name="FreshMart Rewards", number="9300601482214", format="EAN_13", balance="1240", unit="points", group="Shopping", colour="#1F5FAF", starred=True),
        card(2, kind="pass", name="Qantas TSV → BNE", number="M1TAYLOR/SAM EQF4ZT TSVBNEQF 0717 338Y012A0021 100", format="PDF_417",
             shown="QF717 · Seat 12A", when=now + 3 * hour, where="Gate 4", group="Tickets", colour="#E2513B"),
        card(3, kind="pass", name="Cowboys v Broncos", number="NRL-2026-QCB-000112", format="QR_CODE", when=now + 30 * hour,
             where="Queensland Country Bank Stadium, Bay 112", group="Tickets", colour="#1E3A5F"),
        card(4, kind="id", name="Driver licence", number="DL 123 456 789", format="PDF_417", group="ID", colour="#3A3330", expiry=now + 400 * 24 * hour),
        card(5, name="The Townsville Community Library and Information Services Membership Card (Bohle Plains branch)",
             number="LIB-0042-7781-2290", format="CODE_128", colour="#7A3E9D", note="Renew online before the end of the year. " * 4),
        card(6, name="Servo fuel card", number="FUEL7781", format="DATA_MATRIX", group="Fuel", colour="#F5B841"),
        card(7, name="Gym membership", number="0042 7781", format="NONE", colour="#2B6A72"),
        card(8, name="Bunnings gift card", number="6280001234567890", format="CODE_128", balance="50.00", unit="AUD", group="Shopping",
             colour="#0F6B3A", expiry=now + 20 * 24 * hour),
    ]
    path = os.path.join(OUT, "wallet.json")
    with open(path, "w") as f:
        json.dump(cards, f)
    shell(f"am force-stop {PKG}")
    # through /data/local/tmp (adb exec-in doesn't run a shell line, so nothing was written before)
    adb("push", path, "/data/local/tmp/looks-wallet.json", timeout=60)
    shell("chmod 644 /data/local/tmp/looks-wallet.json")
    shell(f"run-as {PKG} sh -c 'mkdir -p files && cp /data/local/tmp/looks-wallet.json files/wallet.json'")
    shell("rm -f /data/local/tmp/looks-wallet.json")
    if "looks-8" not in shell(f"run-as {PKG} cat files/wallet.json"):
        problems.append("the sample cards weren't written into the wallet")
    return cards


def set_config(size, density, font, rotation, night):
    if size:
        shell(f"wm size {size}")
        shell(f"wm density {density}")
    else:
        shell("wm size reset")
        shell("wm density reset")
    shell(f"settings put system font_scale {font}")
    shell("settings put system accelerometer_rotation 0")
    shell(f"settings put system user_rotation {rotation}")
    shell(f"cmd window user-rotation lock {rotation}")
    shell(f"cmd uimode night {'yes' if night else 'no'}")
    time.sleep(3)


def rotation_of(name):
    return "sideways" in name


def go_through(name, cards):
    report.append(f"\n## {name}\n")
    shell(f"am force-stop {PKG}")
    adb("logcat", "-c", "-b", "crash")
    launch()
    first_open()
    time.sleep(2)
    shot(f"{name}: your wallet")
    if rotation_of(name) and screen_size()[0] < screen_size()[1]:
        problems.append(f"{name}: the screen didn't turn sideways (the check couldn't turn it)")
    check_layout(f"{name}, your wallet")
    swipe(1500, 400)
    time.sleep(1)
    shot(f"{name}: your wallet, scrolled")
    check_layout(f"{name}, your wallet, scrolled")
    # back to the top: from inside the list (on the small phone the phone's 400 is on the top bar, which doesn't scroll)
    swipe(900, 2100)
    swipe(900, 2100)
    for c in cards:
        if c["id"] not in ("looks-1", "looks-2", "looks-3", "looks-4", "looks-5", "looks-8"):
            continue
        n = None
        for _ in range(4):
            n = find(c["name"][:24])
            # found, and its strip above the gesture bar, where a person taps it (a card further down is still in the
            # list's words, though cut off at the list's bottom: scrolled up first, as a person would)
            if n is not None and bounds(n) and bounds(n)[1] + 50 < screen_size()[1] - bars()[1] - 24:
                break
            n = None
            swipe(1400, 700)
            time.sleep(1)
        if n is None:
            problems.append(f"{name}: couldn't find **{c['name'][:40]}** in the wallet")
            continue
        tap(n, top=True)
        time.sleep(2)
        if c["kind"] == "id":
            # the lock asks first: the screen behind it (and Android's prompt over it) is what's checked
            time.sleep(2)
            shot(f"{name}: {c['name']} (locked)")
            # the fingerprint or PIN prompt comes up by itself: cancel it (a tap outside it, as people do), leaving
            # the locked card
            # the fingerprint or PIN prompt comes up by itself. This emulator has no fingerprint, so it asks for the
            # PIN set above: type it, and the card should open (its screen stays blank in screenshots, on purpose)
            if find("Tap to cancel") is not None:
                shell("input text 1234")
                shell("input keyevent 66")
                time.sleep(3)
                where_am_i(f"{name}: after the PIN")
                if find("Unlock to show") is not None or find("Tap to cancel") is not None:
                    problems.append(f"{name}: the ID card didn't open after the right PIN")
            elif not on_card(c):
                problems.append(f"{name}: the ID card didn't ask for a fingerprint or PIN when it opened")
            if find("Unlock") is not None:
                check_layout(f"{name}, {c['name']} (locked)")
            where_am_i(f"{name}: after cancelling the ID card's prompt")
        else:
            shot(f"{name}: {c['name'][:40]}")
            check_layout(f"{name}, {c['name'][:40]}")
            swipe(1500, 500)
            time.sleep(1)
            shot(f"{name}: {c['name'][:40]}, scrolled")
            check_layout(f"{name}, {c['name'][:40]}, scrolled")
            # the gift card's Update balance, on the first phone only: type what was spent, see what's left
            if c["id"] == "looks-8" and name == "Phone, light":
                u = find("Update balance")
                if u is None:
                    problems.append(f"{name}: no **Update balance** on the gift card")
                else:
                    tap(u)
                    spent = find("Or what you spent")
                    if spent is None:
                        boxes = [x for x in nodes(dump()) if x.get("class") == "android.widget.EditText"]
                        spent = boxes[1] if len(boxes) > 1 else None
                    if spent is not None:
                        tap(spent)
                        shell("input text 22.50")
                        time.sleep(1)
                    shot(f"{name}: Update balance, spent 22.50")
                    if find("27.50") is None:
                        problems.append(f"{name}: Update balance didn't work out **27.50** left from 50.00 less 22.50")
                    back()
                    back()
        if c["kind"] != "id" or on_card(c):
            back()
        if c["kind"] == "id":
            where_am_i(f"{name}: after leaving the ID card")
            if not in_wallet():
                problems.append(f"{name}: leaving the ID card didn't go back to the wallet")
        swipe(900, 2100)
        swipe(900, 2100)
    add = find("Add")
    if add is not None:
        tap(add)
        shot(f"{name}: Add")
        check_layout(f"{name}, Add")
        back()
    else:
        problems.append(f"{name}: couldn't get back to the wallet's **Add** button")
    if name in ("Phone, light", "Phone, largest text, dark", "Small phone"):
        export_pick(name)
    crash = crashed()
    if crash:
        problems.append(f"{name}: CRASH\n```\n{crash[-3000:]}\n```")


def in_wallet():
    """The wallet itself is on screen (its Add button). The Rust app (0.21.0) is one Android screen, so this is read
    from what's on screen, not from which activity is in front, as 0.20.4's check did."""
    return find("Add") is not None


def on_card(c):
    """A card's own screen (or its lock) is on screen: not the wallet, and the card's name or the lock showing."""
    root = dump()
    if find("Add", root) is not None:
        return False
    return find(c["name"][:24], root) is not None or find("Unlock", root) is not None


def resumed():
    return shell("dumpsys activity activities | grep -m1 -E 'topResumedActivity|mResumedActivity'").strip()


def where_am_i(what):
    """What's on screen, in words (for screens kept out of screenshots, like an ID card's)."""
    top = shell("dumpsys activity activities | grep -m1 -E 'topResumedActivity|mResumedActivity'").strip()
    words = [label(n) for n in nodes(dump()) if label(n)][:14]
    report.append(f"\n_{what}:_ `{top[-90:]}`  \n" + " · ".join(w.replace("\n", " ")[:40] for w in words) + "\n")


def export_pick(name):
    """Settings › Your data › Choose what to export: Wallet's own picker, then with Catima chosen (passes greyed)."""
    gear = find("Settings")
    if gear is None:
        problems.append(f"{name}: couldn't find Settings")
        return
    tap(gear)
    for _ in range(6):
        if find("Your data") is not None:
            break
        swipe(1600, 600)
        time.sleep(1)
    n = find("Your data")
    if n is None:
        problems.append(f"{name}: couldn't find **Your data** in Settings")
        back()
        return
    tap(n)
    pick = find("Choose what to export")
    if pick is None:
        problems.append(f"{name}: couldn't find **Choose what to export**")
    else:
        tap(pick)
        time.sleep(1)
        shot(f"{name}: Choose what to export")
        check_layout(f"{name}, Choose what to export")
        catima = find("Catima")
        if catima is not None:
            tap(catima)
            swipe(1500, 600)
            time.sleep(1)
            shot(f"{name}: Choose what to export, Catima")
        back()
    back()
    back()


def main():
    adb("wait-for-device", timeout=300)
    adb("install", "-r", "-g", APK, timeout=300)
    # the made-up person already answered "Allow screenshots in this app?" with Allow (taken over at the first start):
    # until then the app hides itself and every picture is black (tools/screens-before.sh, as the Screens check)
    if subprocess.run(["bash", os.path.join(os.path.dirname(os.path.abspath(__file__)), "screens-before.sh"), PKG]).returncode:
        sys.exit("couldn't allow screenshots")
    # a screen lock, so an ID card's lock really asks (with none, it says so and opens)
    shell("svc power stayon true")
    shell("locksettings set-pin 1234")
    launch()
    first_open()
    cards = seed()
    configs = [
        ("Phone, light", None, None, "1.0", 0, False),
        ("Phone, dark (true black)", None, None, "1.0", 0, True),
        ("Phone, sideways", None, None, "1.0", 1, False),
        ("Phone, large text", None, None, "1.3", 0, False),
        ("Phone, largest text, dark", None, None, "1.5", 0, True),
        ("Small phone", "720x1280", "320", "1.0", 0, False),
        ("Small phone, large text", "720x1280", "320", "1.3", 0, False),
        ("Small phone, sideways", "720x1280", "320", "1.0", 1, True),
        ("Tablet", "1600x2560", "320", "1.0", 0, False),
        ("Tablet, sideways, dark", "1600x2560", "320", "1.0", 1, True),
    ]
    for name, size, density, font, rotation, night in configs:
        set_config(size, density, font, rotation, night)
        try:
            go_through(name, cards)
        except Exception as e:
            problems.append(f"{name}: the check stopped ({e})")
    set_config(None, None, "1.0", 0, False)
    shell("locksettings clear --old 1234")
    with open(os.path.join(OUT, "report.md"), "w") as f:
        f.write("# Wallet looks: sizes, text, sideways, dark\n\n## Problems\n\n")
        f.write("\n".join(f"- {p}" for p in dict.fromkeys(problems)) if problems else "None found.")
        f.write("\n" + "".join(report))
    print("problems:", len(problems))


main()
