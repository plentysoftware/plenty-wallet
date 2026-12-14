20261214 · Plenty Wallet design handover · 1.0.0

# Plenty Wallet: design handover for the Rust rewrite

**For:** Claude Code, building Plenty Wallet again in Rust on Plenty Core. **From:** the Plenty Wallet design chat, 14 December 2026, after reading the repo (`main` 35eede3 at 0.20.4, and `ci-results`: `screens/`, `looks/`), the Standard 2.4.0, the app layout sheet 1.0.0, the new-app starter 2.4.0, the Plenty Calculator design handover 1.0.0, Plenty Core's look changes 1.2.0, the app's card and its rewrite handover 1.1.0. **Replaces:** `20261212 Plenty Wallet rewrite handover 1.1.0.md`; move that one to `9-Old/`.

Plenty Wallet is turn 5 of 14 (ordinary records, files, charts, receipts). Calculator set the pattern; this handover follows it. Where this handover and `plenty-ui` disagree, fix `plenty-ui` first (Standard §17 rule 9), not the app.

## Contents

1. Read this first
2. Decisions Declan made (14 December 2026)
3. The app: what stays the same
4. Today's app against the Standard: every difference and its fix
5. The screens
6. The new things (in the rewrite release)
7. Settings
8. Rules the app must keep
9. Data: what's kept, the takeover, import and export
10. Inventory: the definition of done
11. Crates
12. For Plenty Core and the Plenty Connect chat
13. Order of work
14. Checks
15. Still open
16. Pictures and where the files go

---

## 1. Read this first

- **Rules that never bend:** no Claude credit anywhere (no `Co-Authored-By`, no `Claude-Session`, nothing in commits, PRs, notes, files or comments); commits as `Declan Plenty <support@plentysoftware.org>`; hold new ideas and bugs in `docs/STATUS.md` under Held until Declan says "go"; plain Australian English, "people" never "users"; every document for Declan named `YYYYMMDD Title X.Y.Z` with the same as its first line; exact copy-paste commands with real values.
- **Outline first.** Before writing code, give Declan the rewrite outline the Standard asks for (§17 rule 7): what you'll build, in what order, the crates, how long. Wait for his go. This handover is what the outline is built from.
- **Our own code.** Today's Kotlin is a guide to what the app does. Don't copy it, or any other project's code (today's `PkPass.kt` follows FossWallet's parser in places: write the .pkpass reader fresh from Apple's published pass format). File formats (pass.json, Catima's CSV, the barcode symbologies) are facts, not code.
- **Android first.** No iPhone work, designs or documents.
- **Click-testing** is Declan's, on his Pixel 9a. Run every code check yourself, fully.
- **Pictures:** the mock-ups are in `4-Apps/Wallet/Designs/` (list in §16), drawn in the true black theme, the default, at 390 px wide (2×), with Plenty Core's own icons and Wallet's own (converted by `tools/icons/convert.py --from app/src/main/res/drawable w_ic_`). Where a screen has no picture, today's app is the design, as §5 says. Today's screenshots are on `ci-results` in `screens/` (every Settings page) and `looks/` (cards, passes, gift cards, Add, Choose what to export, on every size).
- **ID card screens are blank in every screenshot.** That's right: they're kept out of screenshots. The screens check must not call that a problem; check the ID card screen with the takeover test and Declan's click-test instead.

## 2. Decisions Declan made (14 December 2026)

| Decision | Why |
|---|---|
| **A card's own screen uses the app colour in the top bar**, with the card's colour as a **card face** around the barcode | Standard §5.1: bars are always the app colour. The card face keeps what the card's colour was for (telling cards apart at a glance). |
| **Four new things go into the rewrite release itself** (§6): pass logos, gift card balance history, an "Add a card" icon shortcut, the widget putting today's pass first | Declan's call: the same exception to Standard §19.6 as Calculator, Warranty and Weather. Build and check everything 0.20.4 does first, then add these before release. The release note says both. |
| **PDF tickets use Android's own PDF reader** (`PdfRenderer`) through a new shell entry | No pure-Rust PDF renderer is good enough; this is what today's app uses and bundles nothing. A new shell entry needs Declan's yes (Standard §17): given. |
| **Every Standard fix in §4 goes in** | Declan's direction (12 December): anything that breaks the Standard or the layout sheet is fixed in the rewrite. |
| **No bottom bar** | Layout sheet page 3 draws Wallet this way: chips under the search in the top bar. |
| Approved earlier and still standing | One app for cards and passes; **ID cards are never shared**, locked behind fingerprint, face or phone PIN, kept out of screenshots, and can be kept on this phone only; pass updates on any connection, https only, redirects too; Add to calendar (straight to the calendar on Plenty Connect, otherwise the phone's calendar chooser); PDF tickets; a barcode from a photo or screenshot; a notification on the day of a pass; the tile and shortcuts; gift card balances by "how much is left" or "how much did you spend"; the low-balance reminder off by default; Archived stays a chip; the icon (a leather wallet with a green, a blue and a red card). |

## 3. The app: what stays the same

- **Name:** Plenty Wallet · home screen "Wallet" · Quick Settings tile "Wallet"
- **App ID:** `org.plentysoftware.wallet` (debug `.debug`), the same release key (alias `plenty-maps`), so it updates in place.
- **Colours:** app #5C3A21 · accent #F5B841. **Icon:** `Designs/Plenty Wallet.svg`, unchanged; keep the themed one-colour icon (`ic_launcher_monochrome`).
- **Version:** next after 0.20.4. Use **0.21.0 (beta)** unless Declan says otherwise. `VERSION_CODE` must go up (today 15; with one APK per processor, as Calculator 0.21.1 does, version code × 10 + 1/2/3, arm64 highest).
- **Plenty Connect:** collection `wallet`, unchanged (protocol v1 doesn't change: Standard §19.1). Other ways to sync: Sync with another device, and a folder.
- **Internet:** only the person's own Plenty Connect server, and a pass's own `webServiceURL` (https only, redirects too), only for passes that can be updated. Nothing else.
- **Kept class names** (or Android drops what people placed, Plenty Core's `docs/SHELL.md` "widget"): `org.plentysoftware.wallet.MainActivity`, `.WalletWidget`, `.WalletTile`, `.PassAlarmReceiver`, and the `SettingsEntry` alias with `APPLICATION_PREFERENCES`. Shortcut ids stay `card-<id>`.

## 4. Today's app against the Standard: every difference and its fix

| # | Where | Today | The rewrite |
|---|---|---|---|
| 1 | A card's own screen: top bar | The bar takes the card's colour | **App colour bar** (back · the card's name · Star · Edit · ⋮). The card's colour moves to a **card face**: a rounded block in the card's colour with its badge, name and "Card · Shopping", holding the white barcode panel (§5.3). |
| 2 | Secondary buttons (Who sees it, Update balance, Calendar, Check for updates) | Dark filled | **Outlined** (layout sheet page 6). Share stays the one filled, accent button. |
| 3 | Main screen: Add | An "+ Add" pill that covers the right side of the last card | The **round +** (Standard §5.1), spoken "Add a card or pass", and the list padded so it never covers the last card (`plenty-ui`'s pad). |
| 4 | Long-press on a card | Opens the card's menu | **Selects** (Standard §5.3, layout sheet page 3): the top bar becomes "2 selected" with × · Star · Archive · Delete · ⋮ (Move to a group, Take out of the archive). Tap adds or removes; × ends. ID cards can be selected but Share never appears for them. |
| 5 | Delete | "Delete X? It goes to the recycle bin for 30 days" dialog | Straight to the bin, with **"Moved to the bin · Undo"** (Standard §5.3: prefer Undo where it can be put back). The first delete in the app explains the bin once (Plenty Core's). **Remove from my wallet** (a card someone else shared) still asks, because it can't be put back from here. |
| 6 | Add | A slide-up sheet | **Its own screen**, "Add to your wallet" (§5.5). `plenty-ui` has no sheets; Calculator's History made the same move. |
| 7 | New card / Edit card | A ✓ in the top bar | **One Save, pinned full-width at the bottom**, as Warranty's forms (Standard §5.1, a form's foot). Leaving with changes asks once. |
| 8 | Empty wallet | A wallet icon, the line, and two buttons (Add a card or pass · Bring them in from another app) | Title, one line and **one button** (Standard §5.3, layout sheet page 7): Add a card or pass. "Another wallet app" is in Add, and Bring in a backup is on first open. No search bar or chips while empty (nothing to search), no sort icon. |
| 9 | First open | Four pages: Welcome · privacy with "I agree, carry on" · Bring in a backup? · Join your household server? | **One screen** (layout sheet page 7, Plenty Core's `first_open::one_screen` with the third button): icon, name, a three-line promise, **Start fresh** (main), **Bring in a backup**, **Join Plenty Connect** (with the Plenty Connect mark), "Read the privacy policy" (opens the policy, stays on the screen). If another Plenty app on this phone has already joined, **"Use Plenty Connect?"** comes first (Plenty Core's `joined_here`). |
| 10 | Settings main page | A big "⚙ Settings" title on the plain background; no header card | Top bar "Settings" with the search bar in it, then the centred header card (§7.1). |
| 11 | Settings sub-pages | Top bar holds only the back arrow; header card, then the search bar under it | The top bar holds the page's name and the search bar; the header card comes under it (layout sheet page 5). |
| 12 | Groups page | The card counts sit mid-row | Counts **line up on the right**, in the accent, like every value (layout sheet page 5). |
| 13 | Make it yours | Light or dark · True black switch · Plenty colours switch · Theme colour · Accent colour · Names under the tabs (no tabs here) · widget and tile rows at the bottom | Plenty Core's page: **Widgets** first (Add the widget · Add the Quick Settings tile · Widget style · the shortcuts note), then **Theme**, **App colour**, **Accent**, **Same colours in every Plenty app**, Style, Corners, Spacing. No Names under the tabs. On takeover, keep whatever the person had chosen. |
| 14 | Recycle bin | The Kotlin bin page | Plenty Core's sub-page style: header card, **Bring it back** on each item, **Empty bin** in red at the bottom behind a dialog. A card comes back with its photos and pass. |
| 15 | Words | "Sync with your other phone", "Move to a new phone", "Bring in"; Wallet's own text says "your other phone" | Plenty Core's words: **Sync with another device**, **Transfer between devices**, **Bring in a copy**. Wallet's own text says "your other devices" (`w_id_private`, `w_ids_phone_only_info`, `w_ids_phone_only_confirm`, `w_leaves_text`) and "Transfer between devices" (`w_send_once_info`). |
| 16 | About | Credits Fossify, Catima, FossWallet and ZXing; Privacy is third | Version (tap to copy) · Made by Plenty Software · GPL-3.0 · Source code · What's new · Credits · **Privacy last**. Credits: each crate (§11), plus "Catima and FossWallet, for their file formats". No Fossify or ZXing: none of their code is in the rewrite. |
| 17 | Settings row icons | Today's Kotlin icons | Plenty Core's: the one-colour Plenty Connect logo, the paintbrush for Make it yours, the ruler for Format, the globe for Language and region, the outline Send feedback, the six-tooth gear. Wallet's own rows keep `card`, `folder`, `ticket`. |
| 18 | **Bug (today's app):** a pass on a small phone | The pass screen seems not to scroll: on `looks/062` and `063` (Cowboys v Broncos, small phone) the "scrolled" picture equals the first, and Share and Who sees it can't be reached | Every screen scrolls; nothing is cut off at any size (Standard §5.4). Today's app gets fixes only, so this goes on Held for Declan unless he says otherwise. |

## 5. The screens

**The frame every screen shares:** the top bar in the app colour, edge to edge, curved bottom corners, behind the status bar; rounded cards on the plain background; no bottom bar; no light/dark toggle anywhere. Everything comes from `plenty-ui`. Nothing is typed into the app.

### 5.1 The main screen (`Designs/20261214 Plenty Wallet Main screen.png`)

- **Top bar:** "Wallet" · sort (opens the order picker: Most used first ✓ · A to Z · Newest first) · Settings cog, last.
- **Search bar:** "Search cards and passes" (names, numbers, notes, where). No match: "Nothing matches that."
- **Chips:** All · each group in the order made (defaults Shopping, Tickets, ID, Fuel) · Archived, last. The chosen chip is filled in the accent. The one chosen is this phone's own (`filter`, phone-only).
- **Coming up** (label): passes with a time from 6 hours ago to 2 days ahead, soonest first (not while Archived is chosen), as full cards in the pass's colour: the pass's logo (§6.1), its name, "Today, 10:58 pm · Gate 4". Tap opens it.
- **Cards** (label, with the order on the right, in the accent; tapping it opens the order picker): the cards in the chosen **Look**:
  - **Stacked like a wallet** (default): cards overlap like a wallet, each showing its badge, name and one fact on the right (a star and the points, "Locked" for an ID card, "$27.50" for a gift card, otherwise its group). The front card (the last) is open, with its barcode ready to scan.
  - **A list:** the same cards, not overlapping, with space between.
  - Starred cards first, then by the order. "Shared by you" and "Shared with you" show as a small people mark.
- **The round +** in the accent, bottom right: opens Add (§5.5).
- **Tap** a card: its screen. **Hold:** select (§4 #4).
- **Sideways and tablets:** two columns of cards; a pass or card opens beside the list on a tablet.

### 5.2 Selecting (`…Selecting.png`)

Top bar: × · "2 selected" · Star · Archive · Delete · ⋮ (Move to a group · Take out of the archive). Search and chips dim. The selected cards get an accent ring and a tick in the badge. Delete puts them all in the bin with one "Moved to the bin · Undo". Spoken: "FreshMart Rewards, selected".

### 5.3 A card's own screen (`…A card.png`)

- **Top bar:** back · the card's name · Star (filled when starred, "Take the star off" / "Star it") · Edit · ⋮.
- **Card face:** the card's colour, rounded; the badge (initials, or the pass's logo §6.1), the name, "Card · Shopping" (the kind, then the group). Inside it, the **white barcode panel**: the barcode drawn for that format, and under it the number or "Shown under the barcode". A card with no barcode shows its number big; no number: "No number". Photos: Front · Back · Barcode switch under the panel when a card has photos (tap a photo: full screen, pinch to zoom).
- "☀ Screen turned up to full brightness" while the barcode shows (Full brightness setting). The screen stays on while open (Keep the screen on setting).
- **Facts**, two to a row: Balance · When · Where · Valid from · Expires (or "Expired", in words and in a lighter shade, never colour alone).
- **Buttons:** **Share** (accent, filled; never for an ID card) · **Who sees it** (outlined; "Shared" when it is) · then, where they apply, **Update balance** · **Add to calendar** ("Calendar" when it shares a row) · **Check for updates** (an updatable pass).
- **Notes** card, then a pass's **Details on the back** (each back field as a row: label, value in white; links open in the browser).
- **⋮:** Edit · Star it · Move to a group · Share · Add to home screen · Add to calendar · Archive (or Take out of the archive) · Delete (red) or Remove from my wallet (red). ID cards: no Share, no Add to home screen.
- A card shared with you to view only: a line "Declan shared this card with you to view: you can use it, not change it." and no Edit.
- A cancelled pass: "This pass has been cancelled by whoever issued it." above the panel.

### 5.4 A pass, and an ID card (`…A pass.png`, `…ID card locked.png`)

- **A pass** is the same screen: the pass's colour, **its own logo** (§6.1), "Pass or ticket · Tickets", the barcode (PDF417, QR or Aztec), When and Where, Share · Who sees it · Add to calendar · Check for updates, and Details on the back.
- **An ID card** (licence, Medicare card): locked when "Lock ID cards" is on (default). The face is the card's colour with an ID badge; inside it a dark panel: fingerprint mark, **"Unlock to show"**, "ID cards stay hidden until you unlock with your fingerprint, face or phone PIN. They lock again when you leave.", **Unlock** (accent). The phone's own prompt (fingerprint, face or phone PIN). No screen lock on the phone: "This phone has no screen lock, so ID cards can't be locked. Set one in your phone's settings." **Always kept out of screenshots** (the window is secure while an ID card is on screen, whatever Hide from screenshots says). Locks again on leaving the screen or the app.

### 5.5 Add to your wallet (now a screen) (`…Add to your wallet.png`)

- **Top bar:** back · "Add to your wallet".
- **From the card:** Scan the barcode · From a photo or screenshot · Type the number · A gift card · An ID card. **From a file:** A pass or ticket (.pkpass) · A PDF ticket · Another wallet app. Each row: an accent icon, the name and today's line under it.
- Footer: "You can also share a .pkpass, a PDF or a screenshot to Plenty Wallet from any app."
- **Scan:** the shell's camera scanner, every format (§12), "Fit the barcode in the box". Camera permission asked here, with its reason. Then New card with the number and format filled in.
- **Photo or screenshot:** the system picker, then "Looking for a barcode…"; several found: "Which barcode?" (Plenty picker); none: "No barcode found" · "Plenty Wallet couldn't find a barcode in that. Try a clearer picture, or type the number in."
- **A gift card:** scan, then "How much is on it?" (Save / Later). **An ID card:** New card as an ID card.
- **.pkpass / .pkpasses:** opens each pass. **PDF ticket:** every ticket in it, each with its page ("Ticket 2 (page 3)"; named "Home game · 2 of 4"). **Another wallet app:** Choose what to import (§7.6).
- Already there: "That's already in your wallet."

### 5.6 New card / Edit card (`…New card.png`)

- **Top bar:** back · "New card" or "Edit card" (an ID card: the name field reads "What it is", a pass "What it's for").
- **Card:** Name (hint "FreshMart Rewards"). **Number and barcode:** Number · Barcode (format picker; "· guessed" when guessed) · Shown under the barcode ("Only if it's different from the number") · a live preview. A number the format can't draw: "That barcode won't work" · "This number can't be drawn as EAN-13. Check the number, or pick another barcode." · **Use Code 128** / Cancel.
- **Colour:** eight swatches and the colour wheel. **Group and balance:** Group (No group · each group · New group) · Balance · In (Nothing · Points · a currency, default Format's). **Dates:** Valid from · Expires (a pass: When · Where). **Photos:** Front · Back (Take a photo · Choose a picture; "Found the barcode on the photo" when a photo has one). **Notes.** **Sharing:** Where it's kept (On your account · This phone only, ⓘ) · Who sees it (Only you · the household · chosen people, can edit or view only). An ID card shows the ID line instead of Who sees it.
- **Save**, pinned at the bottom (accent). No name: "Give it a name first". Edit card adds **Delete** in red as the last row (to the bin with Undo).

### 5.7 First open (one screen) (`…First open.png`)

- The icon, "Plenty Wallet", and: "Your cards and passes stay on this phone. Nothing is sent anywhere unless you choose Plenty Connect, and there are no ads or tracking. ID cards stay locked and are never shared."
- **Start fresh** (main) · **Bring in a backup** · **Join Plenty Connect** · "Read the privacy policy".
- Then straight to the empty wallet. No questions: everything has a default. Camera and notifications are asked for when first needed.

### 5.8 Empty wallet (`…Empty wallet.png`)

Top bar "Wallet" and the cog only. "Your wallet is empty" · "Add your loyalty cards, memberships, tickets and passes. Scan a barcode, use a screenshot, or open a .pkpass." · **Add a card or pass** (accent). An empty group or Archived: "Nothing here yet." with no button; a search with no match: "Nothing matches that."

### 5.9 Gift cards (`…A gift card.png`)

Balance in Format's currency, Update balance ("Update balance" dialog: "On the card now: $50.00", "How much is left?" and "How much did you spend?": type either and the other is worked out; points cards say "How many points are left?" / "How many did you use?"), and the **Balance history** (§6.2).

### 5.10 Widget, tile, shortcuts and notifications (shell, Kotlin)

- **Widget:** your four most used cards (never an ID card), in the app's colours, following Widget style; tap one to show it. Empty: "Add cards to see them here". New: today's pass first (§6.4).
- **Quick Settings tile:** "Wallet": a pass on the day, otherwise your starred card.
- **Icon shortcuts:** the card you need now and your most used cards (`card-<id>`), plus new **Add a card** (§6.3). **Add to home screen** pins one card (never an ID card); a home screen that can't: "Your home screen doesn't take shortcuts."
- **Notifications:** two channels, kept with today's ids so people's Android settings carry over: `wallet_reminders` ("Reminders") and `wallet_today` ("On the day of a pass", a step louder). On the day: the pass's name, "In 3 hours · 10:58 pm · Gate 4" (how long, the time, where), a **Show pass** button. Others: "Runs out on 30 June 2027"; "Running low: $8.00 left"; "$27.50 left, and it runs out on 29 December 2026"; a pass update: "Updated with the latest from whoever issued it". Never an ID card's number.

## 6. The new things (in the rewrite release)

Build after the rest checks out (§13).

### 6.1 Pass logos (`…A pass.png`, `…Main screen.png`)
- A pass's own `logo.png` (or `@2x`/`@3x`, the best that fits; `icon.png` if there's no logo) shows on its card face instead of the initials badge, and as the badge in Coming up and the list. Drawn on a light rounded tile where the logo needs it so it stays clear on the pass's colour.
- Taken from the .pkpass already kept with the card; nothing is fetched. A pass update brings the new logo. Cards without a pass keep their initials.
- The logo is a picture: spoken as the pass's name, never read out as text.

### 6.2 Gift card balance history (`…A gift card.png`)
- Each Update balance adds a line under **Balance history** on the card's screen: "Spent $22.50" · "3 December 2026" · "$27.50 left". The first line is "Started with $50.00". Points cards: "Used 300 points".
- Hold a line: "Take it off" (it was a mistake): the line goes, the balance stays as it is now. Note under the card: "Each Update balance is kept here. Hold a line to take it off if it was a mistake."
- Kept with the card as a new field `history` (a list of `{at, was, now}`, up to 50, the oldest dropped first). It syncs and exports with the card (Plenty Wallet's own backup; not Catima or CSV). Records keep fields they don't understand (Standard §17 rule 4), so 0.20.4 phones leave it alone.

### 6.3 "Add a card" icon shortcut
- Long-press the Wallet icon: **Add a card** (shortcut id `add`) opens the scanner straight away, beside today's card shortcuts. Back from the scanner goes to Add to your wallet.

### 6.4 The widget puts today's pass first
- On the day of a pass (from 3 hours before a flight or 2 before anything else, as the reminder settings say, until an hour after its time), the widget's first slot is that pass, then the three most used cards. The same rule the tile already follows.

## 7. Settings

### 7.1 The main page (`Designs/20261214 Plenty Wallet Settings.png`)

Built by `plenty-ui`'s shared main page, in the fixed order. Top bar: back arrow, "Settings", search bar "Search settings". Then the header card: Wallet icon, **Wallet**, "Your cards, passes and tickets, and how they show." No words under rows; accent icons; › on rows that open a page.

1. **Plenty Connect** · **Other ways to sync**
2. **Your data · Backups · Recycle bin**
3. **Wallet** (label): **Showing a card · Groups · Pass updates**
4. **Notifications**
5. **Permissions** (Camera · Notifications · App permissions)
6. **Look and feel** (label): **Make it yours · Accessibility · Language and region · Format**
7. **Privacy and security**
8. ~~Advanced~~: none
9. **Help and About** (label): **Help · Send feedback · About**

### 7.2 Showing a card (`…Settings Showing a card.png`)
Header: "Showing a card" · "How cards look in your wallet and at the till."

| Section | Row | Values · default | Key | ⓘ |
|---|---|---|---|---|
| At the till | Full brightness | switch · **on** | `brightness` | The screen goes to full brightness while a barcode shows, so scanners can read it. |
| | Keep the screen on | switch · **on** | `screen_on` | The screen stays on while a card is open. |
| Your cards | Look | Stacked like a wallet / A list · **Stacked** | `look` (`stack`/`list`) | Stacked shows your cards overlapping, with the front one ready to scan. A list shows more at once. |
| | Order | Most used first / A to Z / Newest first · **Most used first** | `sort` (`used`/`name`/`added`) | — |

### 7.3 Groups (`…Settings Groups.png`)
Header: "Groups" · "Sort your cards into groups like Shopping, Tickets and Fuel." One row per group with its count on the right ("3 cards", "1 card"); tap: Rename · Remove the group (red; "Its cards stay, just without a group."). **New group** (+). Names up to 30 letters. Key `groups` (newline-separated; default "Shopping\nTickets\nID\nFuel"; each name up to 100, the whole up to 4000).

### 7.4 Pass updates (`…Settings Pass updates.png`)
Header: "Pass updates" · "New gates and times from the airline or venue."
- **Pass updates:** Any connection / On Wi-Fi / Never · **Any connection** · key `pass_updates` (`any`/`wifi`/`off`) · ⓘ today's words.
- **Check now** (ⓘ "Asks for updates to all your passes now."): checks whatever the connection, then a dialog with how many were updated.
- Note: "Checking a pass contacts whoever issued it (the airline or venue), just as Apple Wallet does. Nothing else is sent."
- Background check every few hours, only for passes coming up.

### 7.5 Notifications (`…Settings Notifications.png`)
Header: "Notifications" · "What Wallet reminds you about, then Android's settings for its notifications."

| Section | Row | Values · default | Key |
|---|---|---|---|
| (top, only while not allowed) | Allow notifications | asks | — |
| Passes and tickets | On the day of a pass | switch · **on** | `pass_reminders` |
| | Before a flight | 1, 2, 3, 4 hours before · **3 hours** (shown while on) | `flight_lead` (minutes, 180) |
| | Before anything else | 30 minutes, 1, 2, 3 hours before · **2 hours** (shown while on) | `event_lead` (120) |
| Cards | Before a card runs out | Never / A week / Two weeks / A month before · **Two weeks** | `expiry_days` (14) |
| Gift cards | Gift card balance | switch · **off** | `gift_reminders` |
| | Running low at | $5, $10, $20, $50 or less, in Format's currency · **$10** (shown while on) | `gift_low` (10) |
| Android | Notification settings | opens Android's page | — |

Each row keeps today's ⓘ words. The Plenty Connect admin's household defaults apply as for every app (Standard §8).

### 7.6 The shared pages, as they apply here
- **Plenty Connect:** what syncs: "Cards, passes and tickets"; Sync now; Resync. **Other ways to sync:** Sync with another device · Sync through a folder. ID cards kept on this phone only stay out of both.
- **Your data (`…Settings Your data.png`):** Choose what to export (Wallet's own picker, §9) · Choose what to import · **Transfer between devices** · **Other apps and files** (the note, then the page listing each app and file and "In and out" / "In only", and the barcodes it reads and shows) · On this phone: What's stored · Reset all settings (red). Reset never touches cards or the ID card lock.
- **Backups:** Plenty Core's scheduled backups: daily or weekly to a folder the person picks, locked with the backup password, the newest 8 kept, and the optional locked copy on Plenty Connect (8 MB or less). ID cards go in backups, Export everything and Transfer between devices like every other card, unless **Keep ID cards on this phone only** is on: then an ID card goes only when it's ticked by hand in Choose what to export (today's `WalletSync.exported`). Exporting an ID card asks for the fingerprint first.
- **Recycle bin:** deleted cards, with their photos and pass, 30 days; Bring it back · Empty bin.
- **Permissions:** Camera ("To scan a card's barcode, and to take photos of the front and back of a card.") · Notifications ("For reminders: a pass on the day, a card about to run out, and a gift card running low.") · App permissions.
- **Make it yours (`…Settings Make it yours.png`):** §4 #13.
- **Privacy and security (`…Settings Privacy and security.png`):** App lock · Hide from screenshots · **ID cards:** Lock ID cards (on, ⓘ) · Keep ID cards on this phone only (off, ⓘ) · the ID line (which of the two lines depends on the setting) · **What leaves your phone** (today's text, "your other devices") · Our promise.
- **Language and region / Format:** shared. Money in Format's currency; dates in the region's format ("Today, 10:58 pm", "30 June 2027").
- **Help:** the repo's `#help`. **Send feedback:** shared. **About:** §4 #16.

## 8. Rules the app must keep

- **ID cards are never shared:** never on the server for anyone else (always `private`), never in Share, Send to a phone nearby, the widget, the tile, shortcuts or Add to home screen; never in Export everything, Transfer between devices or backups while "Keep ID cards on this phone only" is on (then only when ticked by hand in Choose what to export); every export of an ID card asks for the fingerprint first; kept out of screenshots; locked behind fingerprint, face or phone PIN.
- **Lock ID cards** and **Keep ID cards on this phone only** are protected: a settings file can turn them on, never off. Turning the lock off asks for the fingerprint first. Turning phone-only on shows today's confirm ("Keep them here"), takes the server copies off at the next sync and has other devices put theirs in their bins; turning it off puts the cards made phone-only (`ids_made_local`) back on the account.
- ID cards sync to your other devices only while "Keep ID cards on this phone only" is off.
- **Pass updates are https only, redirects too.** A pass can be updated only when it has an https `webServiceURL`, an `authenticationToken`, a `passTypeIdentifier` and a `serialNumber`. Ask with Apple's web service (`GET <webServiceURL>/v1/passes/<passTypeIdentifier>/<serialNumber>`, `Authorization: ApplePass <token>`, `If-Modified-Since`). Only ever the pass's own address; never local or file addresses.
- **Add to calendar** never carries a card's number or barcode: the name, the date (a pass's time, or the day a card runs out) and a note ("Your pass is in Plenty Wallet." / "There's $27.50 left on it. Added from Plenty Wallet."). With Plenty Connect: onto the person's own calendar on the server, a card running out with a reminder two weeks before; without: the phone's calendar chooser.
- **Reminders:** a pass on the day at its lead time (a flight is a `boardingPass` whose transit type is Air or not given); expiry and gift card reminders once each (`reminded_*`, this phone's own).
- **Barcodes:** read and draw QR, Aztec, Data Matrix, PDF417, Code 128, Code 39, Code 93, EAN-13, EAN-8, UPC-A, UPC-E, ITF, Codabar (today's `Barcodes.FORMATS`). Format names stay ZXing's (`QR_CODE`, `EAN_13`, …) in stored records; `NO_BARCODE` for a card that's just a number. Read any spelling (Apple's `PKBarcodeFormatQR`, Catima's) on import.
- **.pkpass reading:** pass.json; the translation for the phone's language (else English, else the first) from `xx.lproj/pass.strings` (UTF-8 or UTF-16 with a byte-order mark); colours as `rgb()`, `rgba()` or hex; dates ISO 8601; dates and money shown in the phone's style; `voided`; `relevantDate` / `relevantDates`; `expirationDate`; `locations[].relevantText` as Where when no field gives it; the title from the route or event, else logo text, organisation, description. A .pkpasses bundle or a PassAndroid zip of pass folders gives every pass. Limits: 30 MB unzipped for one pass, 200 MB for a bundle.
- **Problems in words** (today's words, Standard §6): "Couldn't open that file." · "Plenty Wallet doesn't know this kind of file…" · "There are no passes in that file." · "This backup has a password" / "That password didn't work" · the server's reasons per card (`w_sync_*`). Nothing personal in logs; nothing crashes on a broken file.

## 9. Data: what's kept, the takeover, import and export

**What today's app keeps** (the takeover reads these once, checks them, and moves them into Plenty Core's store; nothing on disk changes shape for files that travel: Standard §19.2):

| Where | Holds | Kept? |
|---|---|---|
| `files/wallet.json` | Every card: `id, kind (card/pass/id), name, number, format, shown, colour (0xAARRGGBB), group, note, balance (as written), unit ("points" or a currency code), from, expiry, starred, archived, front, back, pass (file names), frontHash, backHash, passHash, whenAt, where, made, used, uses, share ("private", "household:view", "people:<id>=edit"…), local, owner ("" or a person's id), rev, dirty, deleted` | Yes, every field, unknown ones kept |
| `files/wallet-files/` | Each card's front, back and .pkpass | Yes, carried across by name |
| `files/wallet-bin/` + the shared bin (kind `wallet`) | Deleted cards and their files | Yes: Plenty Core's bin takeover; keep the kind so old entries can be brought back |
| Shared prefs `plenty_wallet` | The settings in §7 (keys as listed); phone-only: `filter`, `ids_made_local`, `reminded_*` | Settings: yes. Phone-only: carried across, never exported |
| Plenty Connect | collection `wallet`, the card as `serverData()` (files by hash, null clears a date) | Unchanged |
| Sync with another device / folder | `WalletSyncSource` records and files (up to 30 MB each) | Unchanged: Kotlin and Rust phones must pair both ways (Standard §19.3) |
| Send to a phone nearby | QR codes starting `PLENTYWALLET1:` | Unchanged both ways |
| Notification channels, alarms | `wallet_reminders`, `wallet_today`; pass alarms | Same ids; alarms set again after the takeover |

**Import** (Choose what to import, a file shared in, or Add): Plenty Wallet's own backup (.zip with `wallet.json` `{"app":"wallet","version":1,"cards":[…]}` and each card's files; locked with the backup password when set) · Catima (.zip, with or without its own password; `catima.csv` and `card_N_front.png` / `_back.png`) · FossWallet (.pkpasses) · PassAndroid (zip of pass folders) · Apple Wallet (.pkpass, .pkpasses) · spreadsheet (.csv: ours and the usual names other apps use) · PDF tickets · pictures of barcodes. Detect the kind from the content, not the name. Up to `PlentyFiles` limits, 20,000 files in a zip. Already there: skipped.

**Export** (Choose what to export, Wallet's own picker: "Choose the kind of file, then tick what goes in.", groups with Select all / Select none, Also put in: Your settings and look · Your Plenty Connect details, "Export 6 cards"): Plenty Wallet backup (`plenty-wallet-YYYY-MM-DD-HHmm.zip`, can be locked) · Catima (`catima-….zip`, its own password optional; cards only: "Catima doesn't take passes") · Apple Wallet passes (only passes that came as a .pkpass: "Didn't come as a .pkpass") · Spreadsheet (`plenty-wallet-….csv`: Name, Number, Barcode, Shown as, Group, Note, Balance, Unit, Valid from, Expires, Colour, Starred). Cards shared with you aren't exported. ID cards only if ticked, after the fingerprint. "This file won't be locked" warning for other apps' files when a backup password is set. **Old files must import into the new app, and new files into 0.20.4.**

## 10. Inventory: the definition of done

Copy this into `docs/REWRITE.md` and tick each one off against the new app.

**Screens:** Main (stacked and list, every chip, Coming up, search, sort) · Selecting · A card · A pass (with details on the back, cancelled) · An ID card (locked and unlocked) · A gift card · Photos full screen · Add to your wallet · Scanner · Which barcode? · New card / Edit card (card, pass, ID card) · Update balance · Choose what to export · Other apps and files · First open (and "Use Plenty Connect?") · Empty · Settings and every page in §7 · Recycle bin.

**Features (from the website listing, checked against the code):**
- [ ] Add anything: scan, photo or screenshot, type the number, .pkpass, PDF tickets (one pass per ticket, each with its page)
- [ ] Every barcode type (§8), at full brightness, screen kept on
- [ ] Passes: gate, seat and time; updated by whoever issued them (any connection, https only); a reminder on the day (3 hours before a flight, 2 before anything else)
- [ ] Gift cards: the amount on adding; Update balance by what's left or what was spent; low and running-out reminders (off by default)
- [ ] Add to calendar: a pass's day and time, or the day a card runs out; Plenty Connect calendar with a reminder two weeks before, or the phone's chooser; never a number or barcode
- [ ] Quick Settings tile: a pass on the day, otherwise the starred card
- [ ] ID cards: locked, never shared, out of screenshots, phone-only if you like (both settings protected)
- [ ] Move in, move out: every import and export in §9; Choose what to export
- [ ] Plenty Connect: cards on the household server, each shared with the household or chosen people (edit or view only); ID cards never shared; the server's reasons per card
- [ ] Share with someone: Send to a phone nearby by QR code (photos and pass included), or any app; never an ID card
- [ ] Sync with another device (paired by QR code, over Wi-Fi, encrypted) or through a folder; phone-only ID cards stay out
- [ ] Groups (new, rename, remove), star, archive, Most used first / A to Z / Newest first, Stacked / A list
- [ ] Photos of the front and back; a barcode found on a photo
- [ ] Widget (four most used cards), icon shortcuts, Add to home screen
- [ ] Notifications: two channels, Show pass
- [ ] Every Plenty app's shared parts: connect, data, look, privacy, tinker (Standard §8 to §11)
- [ ] **New:** pass logos · gift card balance history · "Add a card" shortcut · today's pass first on the widget

**Permissions:** internet, network state, camera (optional hardware), notifications, biometric. Nothing else.

## 11. Crates

Candidates. Test each on the Pixel 9a, run `cargo deny`, credit each in About and the README, and name them in the outline.

| Job | Crate | Licence | Notes |
|---|---|---|---|
| Reading barcodes from pictures and PDF pages, and drawing every barcode | `rxing` | Apache-2.0 | A pure-Rust port of ZXing's formats (not its code in our repo: a published crate). Check every format in §8 both ways against test vectors made from today's app (number and format in, picture out, read back). If one format falls short, say which in the outline. |
| Live camera scanning | none: the shell's scanner | — | Plenty Core already scans QR codes through the shell (zxing-android-embedded 4.3.0, `files::pick`). Widen it to every format and return the format too (§12). |
| .pkpass, Catima and backup zips (Catima's AES password both ways) | `zip` (with `aes-crypto`) | MIT | Already in Plenty Core. Check it reads and writes Catima's AES-locked zips the way Zip4j did. |
| Spreadsheets | `csv` | MIT or Unlicense | Pure Rust. |
| Photos (resize, rotate by EXIF) and pass images | `image` | MIT or Apache-2.0 | Only the PNG and JPEG features. |
| Dates, time zones for passes | `jiff` | MIT or Unlicense | Uses the phone's zone from the shell (`zone::PhoneZone`). |
| Pass updates over https | `ureq` with `rustls` | MIT or Apache-2.0 | Plenty Core's network piece; redirects followed only to https. |
| JSON | `serde`, `serde_json` | MIT or Apache-2.0 | Already in Plenty Core. |
| PDF pages to pictures | none: Android's `PdfRenderer` through the shell | — | Declan's yes, 14 December 2026 (§2, §12). |

## 12. For Plenty Core and the Plenty Connect chat

**Plenty Core first (Standard §17 rule 9; Declan's standing go covers these):**
1. Shell **scanner for every barcode format**: the existing camera scanner (`files::pick`), widened from QR to the formats in §8, answering the text and the format.
2. Shell **PDF pages to pictures**: Android's `PdfRenderer`, a page at a time at a given width, for any app that reads PDFs (Warranty and Budget receipts too).
3. Shell **screen brightness and keep-on**: full brightness and keep the screen on while a screen asks, back to normal when it closes (the window flags `secure_screen` already sets, beside it).
4. Shell **secure screen per screen**: `FLAG_SECURE` on while one screen is open (an ID card) whatever Hide from screenshots says, and off again after.
5. Shell **unlock with fingerprint, face or phone PIN**: `BiometricPrompt` allowing the device credential, for locking a single thing (ID cards; later locked notes), apart from App lock.
6. Shell **a reminder at a set time**: `AlarmManager.setAndAllowWhileIdle` through a receiver (today's `PassAlarmReceiver`), set again after a reboot and after the takeover; WorkManager isn't close enough for "3 hours before a flight".
7. Shell **pin one shortcut** to the home screen (`requestPinShortcut`), answering whether the home screen took it.
8. Shell **files handed in**: VIEW and SEND of .pkpass, .pkpasses, PDF, pictures, zip and CSV, streamed into Rust through `inbound`'s checks.
9. `plenty-ui` **selecting**: the top bar's selection mode (×, count, actions, ⋮) for any list.
10. `plenty-ui` **a chooser screen** like Add to your wallet (groups of rows with icon, name and a line) if the Settings list can't already be used for it.
11. Check **Add to calendar** (the calendar bridge) carries a time zone and an all-day day, and returns false so the app can fall back to the chooser.

**For the Plenty Connect chat** (it owns the Standard, the layout sheet and the listings):
1. Standard §17 "The shell": add Android's PDF reader (`PdfRenderer`), Declan's yes on 14 December 2026.
2. Standard §19.6: note Declan's exception for Plenty Wallet (four new things in the rewrite release).
3. Standard §5.3 and the layout sheet: a "thing's own screen" with a colour of its own (a card, a calendar) shows that colour inside the content, never in the bar (Wallet's card face).
4. The server: nothing. Collection `wallet` and its records don't change; the new `history` field rides along (records keep fields they don't understand).
5. `apps.py` and the website listing: add pass logos, balance history and the Add a card shortcut to Wallet's features when 0.21.0 is released; "Sync with your other phone" becomes "Sync with another device".

## 13. Order of work

1. **Outline** to Declan (crates, order, time); wait for go.
2. **Plenty Core gaps** in §12 first, each with tests, in a new Plenty Core release.
3. **The model and store:** the card record (§9) with every field, the takeover, the bin.
4. **Barcodes:** reading and drawing every format, with vectors.
5. **.pkpass:** reading, translations, images, bundles; pass updates.
6. **Main screen**, search, chips, order, both looks, selecting.
7. **A card's screen** (card, pass, ID card locked and unlocked), photos, Update balance, Add to calendar, Share, Send to a phone nearby.
8. **Add to your wallet**, the scanner, photos and screenshots, PDF tickets, New card / Edit card.
9. **Settings**, every page in §7.
10. **Data:** import and export both ways, Backups, Transfer between devices, Plenty Connect and Other ways to sync (the household check).
11. **Shell:** widget, tile, shortcuts, notifications, reminders.
12. **Check against the inventory (§10)** with every check green, before any new thing.
13. **The new things** (§6).
14. **Release 0.21.0 (beta)** when every check passes. Release note: "Rewritten in Rust on Plenty Core. Everything is where it was. New: passes show their own logo, gift cards keep a history of their balance, Add a card is on the icon's shortcuts, and the widget puts today's pass first." Then the wrap-up, STATUS and the card.

## 14. Checks

- **Unit tests** for the store, barcodes (every format both ways), .pkpass reading (translations, UTF-16, colours, dates, bundles), CSV both ways, Catima both ways (with and without a password), the backup format both ways, the gift card maths (left ↔ spent), reminders' times, and every rule in §8.
- **Build, screens** (all six: phone, small phone, tablet, sideways, large text, dim dark), and Wallet's own **looks** check (cards, passes, gift cards, Add, Choose what to export); read every screenshot, because this is the rewrite's first release. Every screen scrolls on the small phone (§4 #18).
- **Household check**, debug and release: an old phone's cards come back with their photos; a work phone's stay its own; a Kotlin 0.20.4 phone and the Rust phone keep in step through the server, Sync with another device and a folder; ID cards never reach another person; phone-only ID cards reach nothing.
- **Takeover test:** install 0.20.4; add cards of every kind (a card with photos, a .pkpass, a PDF ticket, a gift card with a balance, an ID card, a shared card, an archived card), groups, a starred card, a widget, a pinned card shortcut, the tile, items in the bin, Lock ID cards on and phone-only on, changed reminders; update to the new app; everything is there, the widget, tile and pinned shortcut still work, reminders still come, and the ID card is still locked.
- **Pass updates:** against a test pass service (https), including a redirect to http (refused) and a 304.
- **Accessibility:** every icon spoken; barcodes spoken as "EAN-13 barcode: 9300601482214"; 48dp targets; contrast (white on every card colour passes 4.5:1, or the text turns dark); largest text with nothing cut off.

## 15. Still open

- **Today's small-phone scrolling bug (§4 #18):** hold it for Declan's go on a fix to the Kotlin app, or leave it to the rewrite.
- **"Phone" in the pairing and Move steps** ("Pair a phone", "Send to a phone nearby", "Scan another phone's code"): Plenty Core's open question; Wallet follows whatever Plenty Core decides.
- **Make it yours extras** (Style, Corners, Spacing): kept, as Plenty Core decided for every app.

## 16. Pictures and where the files go

**Declan puts these in the inbox:**
- This handover → `/srv/plenty-inbox/4-Apps/Wallet/Handovers/`
- The pictures → `/srv/plenty-inbox/4-Apps/Wallet/Designs/`
- `20261212 Plenty Wallet rewrite handover 1.1.0.md` → `/srv/plenty-inbox/9-Old/`

Claude Code then updates the card (`README.md`) and adds a line to `Inbox-log.md`.

**The pictures** (390 px wide at 2×, true black theme):

| Picture | Shows |
|---|---|
| `20261214 Plenty Wallet Main screen.png` | Chips in the top bar, Coming up with pass logos, the stacked look, the round + (§5.1) |
| `20261214 Plenty Wallet Selecting.png` | Long-press selection (§5.2) |
| `20261214 Plenty Wallet A card.png` | App-colour bar and the card face (§5.3) |
| `20261214 Plenty Wallet A pass.png` | A boarding pass with its own logo and details on the back (§5.4, §6.1) |
| `20261214 Plenty Wallet A gift card.png` | Balance history (§5.9, §6.2) |
| `20261214 Plenty Wallet ID card locked.png` | Unlock to show (§5.4) |
| `20261214 Plenty Wallet Add to your wallet.png` | Add as its own screen (§5.5) |
| `20261214 Plenty Wallet New card.png` | The form with Save pinned at the bottom (§5.6) |
| `20261214 Plenty Wallet First open.png` | First open, one screen (§5.7) |
| `20261214 Plenty Wallet Empty wallet.png` | One line and one button (§5.8) |
| `20261214 Plenty Wallet Settings.png` | The main page in its fixed order (§7.1) |
| `20261214 Plenty Wallet Settings Showing a card.png` | §7.2 |
| `20261214 Plenty Wallet Settings Groups.png` | Counts lined up on the right (§7.3) |
| `20261214 Plenty Wallet Settings Pass updates.png` | §7.4 |
| `20261214 Plenty Wallet Settings Notifications.png` | §7.5 |
| `20261214 Plenty Wallet Settings Privacy and security.png` | ID cards and What leaves your phone (§7.6) |
| `20261214 Plenty Wallet Settings Make it yours.png` | Widgets first, Plenty Core's rows (§4 #13) |
| `20261214 Plenty Wallet Settings Your data.png` | Transfer between devices, Other apps and files (§7.6) |

The live design canvas these came from is Declan's, in Claude ("Plenty Wallet design").
