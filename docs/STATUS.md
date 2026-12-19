# Plenty Wallet: status

## Version

Released: **0.22.0 (beta)**, 19 Dec 2026, from `rust` a234729 (pushed to `main` as that exact commit), on Plenty Core v0.33.0 (b75dbcd), VERSION_CODE 17 (APKs 171, 172, 173). Green on a234729: Build 50373186138, Screens 50373186116, Household 50394641636; Release 50406542617 (release and tell-fdroid green); all three APKs (arm64 26 MB, armv7 19 MB, x86_64 30 MB) checked with `apksigner`: SHA-256 `1a5e1a45…d83b`, the family key. Releases on GitHub now: 0.22.0 and 0.21.0 (the fallback); **0.20.4's release was deleted** (its tag kept).

Before it: **0.21.0 (beta), rewritten in Rust** (15 Dec 2026, `v0.21.0 at ba01e3c`), VERSION_CODE 16 (APKs 161, 162, 163), on Plenty Core 0.15.0 (bc4b5da, Wallet's pieces); 0.20.4 (beta), Kotlin.

## The Rust rewrite (branch `rust`)

- **Engine** (`crates/wallet`) and **app logic** (`crates/logic`): done and tested (14 Dec).
- **App** (`crates/app`, 15 Dec): Slint screens on Plenty Core (`ui/wallet.slint`), `lib.rs` (Settings, dialogs, first open, Plenty Connect, App lock), `screens.rs` (the wallet, selecting, a card, a photo, Update balance, Share, Who sees it, Add to calendar, pass updates), `adding.rs` (Add to your wallet, the scanner, pictures, PDF tickets, files handed in, New/Edit card, Choose what to export), `android.rs` (the shell and its hooks). `android/` builds one APK per processor; `build.yml` and `release.yml` as To Do's and Weather's.
- **Plenty Core:** 0.15.0 (bc4b5da: `wallet-core3`, which is wallet-core2 with 0.14.0 merged, released as every app's Core branch has been).
- **Checked on the Pixel 9a (15 Dec, GitHub's debug APK):** see "Checked on the phone" below; screenshots (no personal details) in `/srv/plenty-inbox/4-Apps/Wallet/20261215 Wallet 0.21.0 Pixel screenshots/`. `docs/REWRITE.md` ticks what works in the app.

## Checked on the phone (15 Dec, debug APK from GitHub's Build)

- First open (one screen, Start fresh), the empty wallet (one line, one button), Settings' main page in its fixed order ending Help, Send feedback, About, Plenty Software; Privacy and security (Hide from screenshots, ID cards, What leaves your phone).
- Choose what to import: our spreadsheet (5 cards), a .pkpass with a logo (Coming up, the logo on the card face and the badge, details on the back, Check for updates saying it couldn't), a 2-page PDF (2 tickets, "· 1 of 2", each with its page as the front photo), a picture with one barcode (New card filled in) and with two (Which barcode?).
- The wallet stacked and as a list, chips, search ("Nothing matches that."), the order menu, selecting (hold, the bar, Star/Archive/Delete, Undo within its 4 s), the recycle bin (Bring it back, photos and all).
- A card's screen (card face, barcode, full brightness line, facts two to a row, Share's ways, Send to a phone nearby's QR, Who sees it, Add to calendar's chooser, Move to a group), a gift card (Update balance both ways, Balance history, hold a line: Take it off), Edit card (dates, colours, Save), New card (· guessed, Give it a name first, That barcode won't work · Use Code 128, Throw away your changes?), a photo full screen.
- An ID card: locked, Unlock opens Android's prompt (cancelled: never unlocked), kept out of screenshots while open (the screenshot is black) and not after; its ⋮ has no Share or Add to home screen.
- Settings pages: Showing a card (Look to A list), Groups (New group, Rename/Remove), Pass updates (Check now), Notifications, Make it yours (Widgets first), Your data, Other apps and files, Choose what to export (a spreadsheet saved and read back, then deleted), Backups (Back up now with no folder says so), Plenty Connect (not joined), Other ways to sync, About.
- Reminders: a pass 3 hours ahead (Air) planned at its lead time, shown on the "On the day of a pass" channel with Show pass; expiry reminders planned two weeks before. The places a reminder, shortcut, the tile and Add a card open (`card:<id>`, `quick`, `add`: the scanner, Back to Add to your wallet). Icon shortcuts set with badges. The scanner opens and Back returns.
- Fixed on the way: the app stopped answering when a pass was on the wallet (what's kept locked twice for its logo); Add to your wallet's rows showed as switches; the colour dots' second row; a logic test that failed now and then.

## Not checked, and why

- Unlocking an ID card, App lock, and anything else that needs a fingerprint or the PIN: Declan's (the phone rule).
- Plenty Connect (joining, sync, Who sees it with people, Add to calendar on the server): joining would add a device to the household; the debug build is signed with another key. Other ways to sync (pairing needs a second phone) and a folder sync, Backups to a folder (would write to Declan's storage on a schedule), Transfer between devices.
- Scanning a real barcode (the camera has nothing to point at), so the gift card's How much is on it? after a scan.
- Placing the widget and the tile, pinning Add to home screen: they change the home screen or Quick Settings.
- Files shared to Wallet or opened with it: the app finds a file sent to it (an adb SEND of a picture: "handed: 1 in"), but adb can't give the read permission a real sending app gives, so reading it wasn't checked. Click-test: Share a .pkpass, a PDF or a screenshot to Wallet from another app.
- The takeover from 0.20.4 on the phone (no 0.20.4 install to update; the real Wallet isn't touched); the engine's takeover tests pass.
- Once, after updating the debug build over one that had stopped answering, the app waited at its start; not seen again on a fresh install with the same cards (start-up steps now go to the log).
- Help, Send feedback, Plenty Software, Source code (they open the browser or email).

## 0.22.0 (the alignment round, 18 Dec): released 19 Dec (see Version)

- **0.22.0 ready (19 Dec):** a234729 on `rust`, Plenty Core v0.33.0 (b75dbcd), VERSION_CODE 17: Build 50373186138 (green on its second try: the first stopped in Gradle's packaging with no cause shown, as on 18 Dec), Screens 50373186116 (all six; small-phone re-run after GitHub couldn't be reached), Household 50248886287's successor 50394641636 (debug and release). Before: 5fade9d (Core 0.32.0 content) green on Build 50244629705, Screens 50244629679, Household 50248886287. Not released here: Wallet's release is another helper's (the coordinator, 19 Dec).
- **Plenty Core v0.33.0 (19 Dec, a234729):** the submodule at v0.33.0 (b75dbcd). Join Plenty Connect through Core's one flow (`join_glue!`, `ShellJoin` in `android.rs`, `open_join` from first open and `Tapped::Join`; Wallet's own Use Plenty Connect? screen, paste dialog and join scanning deleted, Transfer's scan kept; a link from outside read with `JoinLink::read`); Help (`HelpScreen`, Wallet's three questions, More help on the web) and Send feedback (`FeedbackScreen`, email or GitHub); two columns on a tablet or sideways (a card beside the wallet, ListDetail's widths); the privacy round through `plenty_shell::privacy_round`; Add the Quick Settings tile asks Android (`widget::request_tile`); the number under a shared barcode (`plenty_codes::draw::words_under`); Choose what to export's Your Plenty Connect details (`connect.json`); `ChoiceDialog`; the text dialog's box takes the focus; debug builds signed with the family's debug key in the repo (`android/app/debug.keystore`, as Talk's). Household is plenty-apps' shared check, whose screens.py does the reinstall and leave-and-join-again itself, so there's no app-owned walk line to change.
- **Plenty Core 0.32.0's list:** `Tapped::Move` (Transfer's six and What's stored, through Wallet's own answers, which were already there) and `Tapped::Open`; `sync_restoring`: Wallet keeps its own round (`kept::sync`), which already ran `client.restore` with its `Restorer` before every round, and its `AppInfo` already sent `group` and `install`; `tools/slint.sh` in Build, Release, Screens and `tools/build-rust.sh`; `GPL-3.0-only`; photos only through `files::Pick::Image` (Add a picture, a card's photos, Other apps and files' picture). From older Cores: `PlentyActivity` (a file shared in, a reminder, the widget, the app-settings button or a join link while open), FirstOpen's `whole-icon`, the privacy round (below), `settings::App.export` (a password, no Plenty Connect details).
- **Privacy round:** Clear the clipboard (Copy the number), offline mode, a proxy for pass updates, What this app sent (`files/privacy-sent.json`), Is this app genuine? in About, ID cards kept out of recordings and shared screens (`shield::sensitive`), the private keyboard while New card or Edit card is open. Not Share privately or plain names (photos are drawn again smaller when added; a shared barcode is drawn fresh) and not Lock exports (Wallet's exports have their own password).
- **Phone click-through (18 Dec) fixed:** Back after Save on New card left the app (the window now takes Back's focus back on every screen change); New card said "No barcode" before a number (now "From the number you type"); the colours moved below the fields; a card's top bar names its kind, so the name isn't said twice; the full-brightness line is a button (Turn down / Turn up); Add to your wallet's lines shortened and the empty wallet names every way in. Join Plenty Connect's camera-only route and missing paste wait for Core 0.33.0's join (the brief: leave joining).
- **Alignment findings (part 1 §0 and §5) fixed:** rows that did nothing (Permissions, Help, Plenty Software, Other apps and files: each row now brings its file in, a picture through the photo picker), wrapped rows, the gesture bar, Privacy last in About and Going online's words (Core 0.32.0), the privacy round, `PlentyActivity`, Screens with made-up cards before the first start (`tools/screens_seed.sh`) and a whole walk's time, Household's black pictures (plenty-apps' shared check now allows screenshots first), Take a photo, Pass updates' On Wi-Fi (an unmetered network, `media::unmetered`).

## Feature parity (0.22.0)

Against 0.20.4 (Kotlin, `main` before the rewrite), the design handover, REWRITE.md and the Standard.

- [x] The wallet: stacked or a list, chips (All, groups, Archived), Coming up with logos, search, three orders, starred first, selecting (Star, Archive, Delete with Undo, Move to a group)
- [x] A card: face, barcode at full brightness with the screen kept on (now with a tap to turn it down), photos front and back and full screen, facts, notes, a pass's back fields, cancelled passes, ID cards locked with Unlock
- [x] A card's ⋮: Edit, Star, Move to a group, Share, Copy the number (new), Add to home screen, Add to calendar, Archive, Delete / Remove from my wallet
- [x] Gift cards: the amount on adding, Update balance both ways, balance history
- [x] Adding: scan, a photo or screenshot (Which barcode?), type the number, a gift card, an ID card, .pkpass and .pkpasses, PDF tickets, another wallet app, files shared in
- [x] Words shared in start New card with that number (0.20.4's ReceiveActivity; back in 0.22.0)
- [x] New card / Edit card: name, number with Scan beside it (back in 0.22.0), barcode with "· guessed", shown words, Kind: Card, Pass or ticket, ID card (0.20.4's chips; back in 0.22.0), colours and the wheel, group, balance and unit, dates, photos (Take a photo, new in 0.22.0; Choose a picture), notes, Where it's kept and Who sees it, Delete, Throw away your changes?
- [x] Share: Send to a phone nearby, the .pkpass, the barcode picture (with a white border again in 0.22.0), as words; never an ID card
- [x] Import and export: Plenty Wallet backup, Catima (with a password or not), FossWallet, PassAndroid, Apple passes, a spreadsheet, PDF and pictures; Choose what to export
- [x] Settings: Showing a card, Groups, Pass updates (Check now), Notifications, Permissions, Make it yours with the widget, Privacy and security (App lock, Hide from screenshots, Lock ID cards, ID cards on this phone only, the privacy round), Your data, Backups, Recycle bin, Help, About
- [x] Reminders: a pass on the day with Show pass, expiry, a gift card low or running out; a notice when a pass updates itself in the background (back in 0.22.0)
- [x] Pass updates: any connection, On Wi-Fi (really unmetered from 0.22.0) or off
- [x] Widget (today's pass first), icon shortcuts with Add a card, the Quick Settings tile, Add to home screen
- [x] Plenty Connect, Who sees it, the server's reasons, Add to calendar on the server; sync with another device; sync through a folder; backups to a folder
- [x] Add the Quick Settings tile asks Android (0.20.4's `requestAddTileService`; Core 0.33.0's `request_tile`)
- [x] Choose what to export › Your Plenty Connect details (0.20.4's tick; back with Core 0.33.0)
- [x] The barcode picture's number printed under it (Core 0.33.0's `words_under`)
- [x] Sideways and tablets: a card beside the wallet (handover §5.1; Core 0.33.0's ListDetail widths)
- [x] Join Plenty Connect: Use Plenty Connect?, Scan the QR code, Paste a join link (Core 0.33.0's one flow)
- [x] Help and Send feedback as pages in the app (Core 0.33.0)
- Dropped on purpose by the handover: holding a card opens selecting (0.20.4 opened its ⋮), and the empty wallet's Bring in (on first open).

## Decisions made for Declan

- 14 Dec: workspace as Calculator's (0.21.0, GPL-3.0-or-later, `crates/wallet`). Crates: `jiff`, `serde`/`serde_json`, `rxing` 0.9.4 (Apache-2.0, image features off), `zip` 9 with AES (MIT), `flate2` pure Rust (MIT/Apache-2.0). Reason: handover §11; zip and flate2 as Plenty Core has them; our own small CSV reader, so Catima's blank-line parts read as 0.20.4 read them.
- 14 Dec: barcode and file vectors made from 0.20.4's own libraries in the Gradle cache (ZXing 3.5.3, kotlinx 1.11.0) by `tools/barcode-vectors` and `tools/file-vectors`. Reason: real known-good output, not hand-made.
- 14 Dec: Aztec drawn with no margin, as ZXing 3.5.3 does (rxing would add one); pictures read through a grey image (rxing's colour source misreads cropped parts). Reason: the same dots as 0.20.4.
- 14 Dec: a card with no barcode stays `"NONE"` in records (handover §8 says `NO_BARCODE`, which is 0.20.4's constant's name, not its value). Reason: the same data.
- 14 Dec: handover §4 #15 rewords in `words/changed.json`; `w_id_private_phone` changed too ("your other devices"), though not listed. Reason: the same words everywhere.
- 14 Dec: What this app sends is two switches, Cards, passes and tickets · Wallet's settings; ID cards stay with their own protected setting. Reason: one collection; a third ID switch would fight "Keep ID cards on this phone only".
- 14 Dec: money in Format's currency shows its symbol ("$27.50"), any other its code ("USD 27.50"); a pass's dates in Australian short/medium/long forms. Reason: Java's locale formats aren't in Rust; same look for Australia.
- 14 Dec (people may notice): pass updates also refuse addresses on this phone or its network, the pass's own address included (0.20.4 only checked https). Reason: handover §8 "never local addresses".
- 14 Dec (people may notice): every export of an ID card asks for the unlock (0.20.4: only when locked or phone-only). Reason: handover §8.
- 14 Dec (people may notice): an empty group or Archived says "Nothing here yet." (0.20.4: "Nothing matches that."). Reason: handover §5.8.
- 14 Dec: balance history shows a top-up as "Added $20.00" / "Added 300 points", and points left as "940 points left". Reason: the handover only shows spending.
- 14 Dec: pass.json read strictly but with trailing commas allowed; a broken pass says "Couldn't open that file." (0.20.4 showed English error codes). Reason: plain words, nothing crashes.
- 14 Dec: fields from elsewhere kept on cards and sent to Plenty Connect, but not written in files; `history` is written only on cards that have one. Reason: 0.20.4 files stay byte for byte.
- 14 Dec: balances are exact decimals up to 18 places either way; a settings file value of the wrong kind is left out; rxing calls are guarded against panics. Reason: outside input never crashes.
- 14 Dec: backups keep Plenty Core's number (`default_keep`), never the engine's. Reason: Declan's rule.
- 15 Dec: Plenty Core `wallet-core3`: in the merge with 0.14.0 main's shapes won where both sides held the same pieces (notifications' `show_at`, widgets' `refresh`/`refresh_all`/`provider_of`); HEAD's unused `Notice.opens` and `widget::provider` alias dropped. Reason: the released code the other apps use.
- 15 Dec: the app keeps To Do's and Weather's shape (one `run`, a `Ui` state, `on!` wiring) split into `lib.rs`, `screens.rs`, `adding.rs`. Reason: the same pattern as the released apps.
- 15 Dec (people may notice): photos are added with Choose a picture only; Take a photo needs a camera entry in the shell that isn't there yet (held for Plenty Core).
- 15 Dec (people may notice): Choose what to export leaves out "Your Plenty Connect details" for now (what Plenty Core's file holds for it isn't settled); settings can go in.
- 15 Dec: Choose what to import reads any file straight away (a Plenty Core file brings its cards and settings) without the data/settings dialog. Reason: Wallet's files hold one kind of thing.
- 15 Dec: a shared barcode picture is the barcode alone, without its words printed under it (no text drawing in Rust yet).
- 15 Dec: Check now and Check for updates say the result as a message, not a dialog.
- 15 Dec: Pass updates' "On Wi-Fi" can't yet tell Wi-Fi from mobile data (no check in the shell): it checks on any connection the background job gets. Held for Plenty Core.
- 15 Dec: Add the Quick Settings tile says how to add it by hand; Add the widget asks the home screen (Android's own dialog).
- 15 Dec: the start-up steps go to the phone's log ("start 1" … "start 9", the number of files handed in): no names or numbers.
- 15 Dec: VERSION_CODE 16 (one above 0.20.4's 15); APKs 161 armv7, 162 x86_64, 163 arm64. The same app id, release key and signing secrets as 0.20.4.
- 17 Dec: the old Kotlin app/ removed on rust; main gets it at the next release. Screens now checks the Rust app with Plenty Core's screens check on the six screens, as Calendar and Camera do. Before the first start, tools/screens-before.sh has the made-up person allow screenshots (shared_prefs/Prefs.xml, taken over at the first start): until that's answered the app hides itself, so every picture was black (Price Tracker's find, 17 Dec); a broken step fails the check. Looks does the same before its own run, and builds the Rust app as Household does; tools/looks.py reads the card screen and the wallet from what's on screen (the Rust app is one Android screen; 0.20.4's check asked which activity was in front), and a work branch's results go to looks-<branch>. Household keeps plenty-apps' shared check (its scenarios and the release build), whose one Gradle task, android/'s :app:checkDebug or :app:checkRelease, builds the Rust library for the emulator first (tools/build-rust.sh), as Files and Music do; its pictures are still black (it has no step before the first start). The root settings.gradle.kts, build.gradle.kts and gradle/libs.versions.toml went with app/ (the Rust build uses android/'s own); gradlew, gradle/wrapper and gradle.properties stay. tools/words.py read app/'s strings once; to run it again, take them from the old tag.
- 17 Dec: Looks on the Rust app (run 49900324078, looks-rust on ci-results) now really fills the wallet: 0.20.4's check wrote its sample cards with adb exec-in, which wrote nothing, so it found no cards (main's report says so too). It now finds, for the app's next round: on the small phone (720 x 1280), the last card (Bunnings gift card) in the wallet and a card's Share and Who sees it sit under the gesture bar, and with large text Add's 'Another wallet app' row does too. 'Didn't turn sideways' is the check's own (main's report has it as well).
- 17 Dec: small phone gesture bar. The wallet and a card's page now stop above the gesture bar (the bottom inset taken once, on the screen's layout outside the scroll; 9675193), so scrolled, the last card, Share and Who sees it sit above it (Looks run 49933003881 at 9f07ede, looks-rust). Looks now scales its swipes to the screen (on the small phone they fell off it, so its 'scrolled' pictures never scrolled), checks the layout scrolled too, and taps a card above the gesture bar (b687cbe, 9f07ede). Still listed: the wallet's cut-off last card and, small phone sideways (it doesn't turn, so it's portrait), Share and Who sees it unscrolled: the pictures show them cut off at the list's bottom with nothing under the bar, but Slint gives the cut-off rows their whole size, so the check counts them; the check is left as is. Add's 'Another wallet app' (large text) is Plenty Core's ChooserScreen, which still scrolls behind the bar, and its rows overlap at large text on the small phone: for Plenty Core, not patched here.
- 17 Dec, Declan ("all yes"): **every app's backup carries the bin.** The Plenty Wallet backup zip (backups, Export everything and Transfer between devices) also holds `bin.json` (the bin's entries with when each was deleted) and each binned card's photos and pass as `bin/<name>`, which 0.20.4 and older builds leave out (an ID card stays out while ID cards are kept on this phone only); bringing one in puts each back in the bin with its time and files, skips one already in the bin, one whose card is live here and one that has waited 30 days, and a card in this phone's bin is no longer added back live from an older backup (`data::tests::the_bin_goes_in_the_backup_and_comes_back_to_the_bin`). Also: Screens pictures keep showing the app already set up for first open; the privacy round's design calls are accepted as in Plenty Core's STATUS.

## Held (waiting for Declan's go)

- Today's small-phone scrolling bug in 0.20.4 (handover §4 #18, §15).
- For Plenty Core: a camera photo entry (Take a photo), a metered-network check (Pass updates On Wi-Fi), the Groups page's counts in the accent (layout sheet; Plenty Core's rows show values in grey), Privacy last in About (Plenty Core puts it first), a Settings sub-page opening scrolled like the page before it.

## Open questions

- 15 Dec (decided for Declan): colours: 0.20.4 offers twelve; the handover's form shows eight swatches. Keep all twelve: a rewrite keeps everything the old app did, and nobody's chosen colour may disappear.

## For the Plenty Core chat

- Handover §12 pieces are in Plenty Core 0.15.0 and used by the app. Still wanted: Take a photo, a metered-network check, Groups counts in the accent, Privacy last in About, sub-pages opening at their top, "Going online" saying "Switch off any you don't want" over rows that are notes.

## For the Plenty Connect chat

- Handover §12: Standard §17 shell (PdfRenderer), §19.6 exception, §5.3 card face, listing. Nothing for the server.
