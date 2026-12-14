# Plenty Wallet: status

## Version

0.20.4 (beta) released, December 2026 (Kotlin, shared code plenty-apps 3c7eaa8). **0.21.0 in Rust** under way on branch `rust`.

## The Rust rewrite (branch `rust`)

- **Engine done (14 Dec):** `crates/wallet`, the rules and data with no screens, no phone calls and no Plenty Core: the card record, balances and history, all 13 barcodes (rxing, dot for dot against ZXing 3.5.3), .pkpass and pass updates, Catima, the spreadsheet, the backup byte for byte with 0.20.4 (vectors made by real kotlinx 1.11.0), import, the store and every sync rule, Plenty Connect, other ways to sync, sharing, reminders, calendar, what each screen shows, settings, What this app sends and the words. `docs/REWRITE.md` has the inventory with "Engine:" ticks.
- **Next:** the outline to Declan (handover §13), Plenty Core's pieces in §12, then the app crate.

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

## Held (waiting for Declan's go)

- Today's small-phone scrolling bug (handover §4 #18, §15).

## Open questions

- 15 Dec (decided for Declan): colours: 0.20.4 offers twelve; the handover's form shows eight swatches. Keep all twelve: a rewrite keeps everything the old app did, and nobody's chosen colour may disappear.

## For the Plenty Core chat (handover §12, not the engine's)

- Scanner for every format with the format back · PDF pages to pictures · brightness and keep-on · secure screen per screen · unlock for one thing · alarm at a set time · pin one shortcut · files handed in · selecting · chooser screen · calendar bridge with zone, all-day and a false answer. Also: SHA-256 file hashes and picture decoding (the engine takes them as given).

## For the Plenty Connect chat

- Handover §12: Standard §17 shell (PdfRenderer), §19.6 exception, §5.3 card face, listing. Nothing for the server.
