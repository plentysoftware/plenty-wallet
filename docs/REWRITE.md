# Plenty Wallet in Rust: the definition of done

Copied from `docs/handovers/20261214 Plenty Wallet design handover 1.0.0.md` §10. Tick each one off against the
new app. A line is ticked only when the whole of it works in the new app; what the engine (`crates/wallet`)
already does for a line is noted under it as "Engine:". The engine is the rules and data only: no screens, no
phone calls, no Plenty Core.

## The app (`crates/app`, 15 December 2026)

Every screen in the list below is built and was gone through on the Pixel 9a with GitHub's debug APK, except where
`docs/STATUS.md` "Not checked" says why (the ID card's unlock, Plenty Connect, other ways to sync, the camera on a
real barcode, the widget and tile on the home screen, files shared in). A line stays unticked until Declan's
click-test and the takeover test have passed on it.

- App: [x] Main (stacked, list, chips, Coming up with logos, search, order) · [x] Selecting · [x] A card · [x] A pass (back, logo, Check for updates) · [x] ID card locked (unlock: Declan) · [x] A gift card (Update balance, history) · [x] Photos full screen · [x] Add to your wallet · [x] Scanner opens · [x] Which barcode? · [x] New card / Edit card (card, ID card; a pass by import) · [x] Update balance · [x] Choose what to export · [x] Other apps and files · [x] First open · [ ] Use Plenty Connect? (needs a joined app with the release key) · [x] Empty · [x] Settings pages · [x] Recycle bin
- App: [x] PDF tickets · [x] pictures · [x] .pkpass · [x] spreadsheet in and out · [x] reminders with Show pass · [x] shortcuts set · [ ] widget, tile and pinning on the home screen · [ ] Plenty Connect, other ways to sync, backups to a folder · [ ] files handed in

## Screens

- Main (stacked and list, every chip, Coming up, search, sort) · Selecting · A card · A pass (with details on the back, cancelled) · An ID card (locked and unlocked) · A gift card · Photos full screen · Add to your wallet · Scanner · Which barcode? · New card / Edit card (card, pass, ID card) · Update balance · Choose what to export · Other apps and files · First open (and "Use Plenty Connect?") · Empty · Settings and every page in §7 · Recycle bin
  - Engine: [x] Main: chips (All, groups, Archived), the chosen chip back to All when its group goes, search (name, note, group, where, number but never an ID card's), the three orders, Coming up (6 hours ago to 2 days ahead, not in Archived), stacked or list (list while searching), "Your wallet is empty" with one button, "Nothing matches that." / "Nothing here yet." (`views::main`) · [x] Selecting: the ⋮ items, no Share (`views::selection_menu`) · [x] A card: badge initials, "Card · Shopping", caption or "No number", the facts with Expires/Expired, the ⋮ in the handover's order, Remove from my wallet asks first, who can change a shared card and the line under it (`views`) · [x] A pass: fields, back fields, cancelled (`pkpass::Pass`) · [x] ID card: never shared, "Locked" (`views::subtitle`, `views::menu`) · [x] A gift card: Update balance both ways, balance history (`balance`, `history`) · [x] Which barcode? rows (`barcode::Found::row`) · [x] New card / Edit card: name field per kind, "· guessed", Give it a name first, That barcode won't work + Use Code 128, units, trims (`views::save_check`, `tidy_for_save`, `units`) · [x] Choose what to export (`data`) · [x] Other apps and files with In and out / In only and the barcodes (`data::other_apps`, `barcode::all_labels`) · [x] Settings pages' rows (`settings::showing_rows`, `notification_rows`, `pass_update_rows`, `id_rows`) · [x] Recycle bin entries, brought back with their files (`store`)

## Features (from the website listing, checked against the code)

- [ ] Add anything: scan, photo or screenshot, type the number, .pkpass, PDF tickets (one pass per ticket, each with its page)
  - Engine: [x] the kind of file from its content (`import::kind`) · [x] .pkpass and bundles (`pkpass`) · [x] barcodes found in pictures, 2D first then longest (`barcode::find`) · [x] PDF tickets from the shell's page pictures: one per barcode, duplicates once, "Home game · 2 of 4", "Ticket 2 (page 3)", in Tickets when that group is yours (`import::tickets_in_pages`, `tickets_to_cards`) · [x] a picture's name unless it's a camera's (`import::picture_name`) · [x] the guess for a typed number (`barcode::guess`) · [x] "That's already in your wallet." (`Store::add_all`, `import::added_words`)
- [ ] Every barcode type (§8), at full brightness, screen kept on
  - Engine: [x] all thirteen formats drawn dot for dot as ZXing 3.5.3 draws them with 0.20.4's settings, and read back (`barcode`, `tests/barcodes.rs`) · [x] can-draw rules as ZXing's · [x] any spelling read · [x] spoken "EAN-13 barcode: 9300601482214" · [x] `brightness` and `screen_on` settings
- [ ] Passes: gate, seat and time; updated by whoever issued them (any connection, https only); a reminder on the day (3 hours before a flight, 2 before anything else)
  - Engine: [x] pass.json, translations (UTF-8 or UTF-16), colours, dates, title, Where, logos, limits (`pkpass`) · [x] the update request, https-only redirects (never this phone's network), 304, the same pass only, the card updated (`pkpass::update_request`, `redirect`, `read_update`, `apply_update`) · [x] `pass_updates` any/wifi/off, which passes are checked · [x] on-the-day reminders, flights by transit type (`remind`)
- [ ] Gift cards: the amount on adding; Update balance by what's left or what was spent; low and running-out reminders (off by default)
  - Engine: [x] exact decimal maths both ways (`balance`) · [x] low and money-left-before-it-runs-out reminders, once each (`remind::due`)
- [ ] Add to calendar: a pass's day and time, or the day a card runs out; Plenty Connect calendar with a reminder two weeks before, or the phone's chooser; never a number or barcode
  - Engine: [x] both events, all-day as midnight UTC, the notes, the reminder only the Plenty Connect way (`calendar`)
- [ ] Quick Settings tile: a pass on the day, otherwise the starred card
  - Engine: [x] `views::quick_card`
- [ ] ID cards: locked, never shared, out of screenshots, phone-only if you like (both settings protected)
  - Engine: [x] always private on the server, never in Share, Send to a phone nearby, the widget, the tile or shortcuts (`record`, `sync`, `share`, `views`) · [x] a file can only turn the two settings on; turning the lock off needs an unlock, phone-only on needs the confirm (`settings`) · [x] phone-only made, swept and put back (`Store::apply_ids_phone_only`, `sweep_ids_phone_only`) · [x] another device's taking one off puts it in the bin here (`Store::from_server`)
- [ ] Move in, move out: every import and export in §9; Choose what to export
  - Engine: [x] Plenty Wallet backup byte for byte with 0.20.4 (`backup`, `tests/vectors.rs`) · [x] Catima both ways, with or without its AES password (`catima`) · [x] spreadsheet both ways, ours and other apps' columns (`sheet`) · [x] .pkpass / .pkpasses / PassAndroid in, passes out (`pkpass`, `data::passes_file`) · [x] what each export takes, ID cards only when ticked, the unlock, "This file won't be locked", the button's words, file names (`data`)
- [ ] Plenty Connect: cards on the household server, each shared with the household or chosen people (edit or view only); ID cards never shared; the server's reasons per card
  - Engine: [x] collection `wallet`, changes in 200s, answers, files up and down by hash, pulled changes, restore of an old install's cards, leaving (`sync`, `phone::Restore`, `Store`) · [x] the server's reasons per card in words, "and 2 more" (`sync::refusals`)
- [ ] Share with someone: Send to a phone nearby by QR code (photos and pass included), or any app; never an ID card
  - Engine: [x] `PLENTYWALLET1:` both ways, ID cards refused, the pass, the picture's size and words, the words (`share`)
- [ ] Sync with another device (paired by QR code, over Wi-Fi, encrypted) or through a folder; phone-only ID cards stay out
  - Engine: [x] 0.20.4's records with `uid` and file hashes, what's included, writing, deleting, files (`phone`)
- [ ] Groups (new, rename, remove), star, archive, Most used first / A to Z / Newest first, Stacked / A list
  - Engine: [x] `settings::Settings::new_group`, `rename_group`, `remove_group`, `views::regroup`, `group_count`, the orders and looks
- [ ] Photos of the front and back; a barcode found on a photo
  - Engine: [x] file names and file changes kept with the card, into and out of the bin (`Store`, `FileOp`) · [x] `barcode::find`
- [ ] Widget (four most used cards), icon shortcuts, Add to home screen
  - Engine: [x] `views::widget_cards`, `shortcut_cards`, `shortcut_id` (`card-<id>`), never an ID card
- [ ] Notifications: two channels, Show pass
  - Engine: [x] `wallet_reminders`, `wallet_today`, the words, 0.20.4's notification ids, the next alarm (`remind`)
- [ ] Every Plenty app's shared parts: connect, data, look, privacy, tinker (Standard §8 to §11)
  - Engine: [x] every setting's key, default and range, phone-only keys, Reset keeps the ID settings, What's stored (`settings`) · [x] backups kept by Plenty Core's number (`data::backups_to_remove`)
- [ ] **New:** pass logos · gift card balance history · "Add a card" shortcut · today's pass first on the widget
  - Engine: [x] the logo picked from the pass (`Pass::logo`) · [x] `history` up to 50, words, Take it off (`history`) · [x] shortcut id `add` · [x] today's pass first (`views::widget_cards`, `remind::on_the_day`)
- [ ] **New for every syncing app:** What this app sends, and the Stays on this phone note
  - Engine: [x] two switches (Cards, passes and tickets · Wallet's settings) and the filter every sync path uses (`sync::Sends`) · [x] the note (`sync::stays_note`)

**Permissions:** internet, network state, camera (optional hardware), notifications, biometric. Nothing else.

## The rules the engine must keep (handover §8)

- [x] ID cards never shared, in every path listed above.
- [x] The two ID settings protected.
- [x] Pass updates https only, redirects too, never local addresses; only passes with an https address, a token, a type and a serial.
- [x] Add to calendar never carries a number or barcode.
- [x] Reminders at their lead times, once each.
- [x] Barcodes: the thirteen, ZXing's names kept, `NONE` for just a number, any spelling read.
- [x] .pkpass reading as listed, with its limits (30 MB a pass, 200 MB a bundle, 20,000 files).
- [x] Problems in words, never a crash on a broken file.
