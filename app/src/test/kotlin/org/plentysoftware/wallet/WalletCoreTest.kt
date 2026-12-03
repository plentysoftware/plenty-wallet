package org.plentysoftware.wallet

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

class WalletCoreTest {

    // ------------------------------------------------------------------ barcodes

    private fun pixels(number: String, format: String): Triple<IntArray, Int, Int> {
        val m = Barcodes.encode(number, format, 600, 240)!!
        // a quiet border round it, like a photo
        val pad = 40
        val w = m.width + pad * 2
        val h = m.height + pad * 2
        val px = IntArray(w * h) { 0xFFFFFFFF.toInt() }
        for (y in 0 until m.height) for (x in 0 until m.width) if (m.get(x, y)) px[(y + pad) * w + x + pad] = 0xFF000000.toInt()
        return Triple(px, w, h)
    }

    @Test
    fun everyFormatDrawsAndReadsBack() {
        val samples = mapOf(
            "QR_CODE" to "M1TAYLOR/SAM ECA412 TSVBNE",
            "CODE_128" to "PLENTY-2026-0042",
            "EAN_13" to "9300601482214",
            "EAN_8" to "96385074",
            "UPC_A" to "036000291452",
            "CODE_39" to "ABC-123",
            "CODE_93" to "ABC123",
            "ITF" to "12345678901231",
            "PDF_417" to "DAQ123456789 LICENCE",
            "AZTEC" to "Aztec ticket 77",
            "DATA_MATRIX" to "DM-0099",
            "CODABAR" to "A40156B",
        )
        for ((format, number) in samples) {
            val (px, w, h) = pixels(number, format)
            val found = Barcodes.find(px, w, h)
            assertTrue("$format should read back, got $found", found.any { it.text == number && it.format == format })
        }
    }

    @Test
    fun aLightOnDarkCodeIsStillFound() {
        val (px, w, h) = pixels("INVERTED-1", "QR_CODE")
        for (i in px.indices) px[i] = px[i] xor 0x00FFFFFF
        assertEquals("INVERTED-1", Barcodes.find(px, w, h).first().text)
    }

    @Test
    fun guessesTheBarcodeFromTheNumber() {
        assertEquals("EAN_13", Barcodes.guess("9300601482214"))
        assertEquals("CODE_128", Barcodes.guess("9300601482216")) // bad check digit: not an EAN
        assertEquals("EAN_8", Barcodes.guess("96385074"))
        assertEquals("UPC_A", Barcodes.guess("036000291452"))
        assertEquals("CODE_128", Barcodes.guess("MEMBER 4471"))
        assertEquals("QR_CODE", Barcodes.guess("x".repeat(60)))
        assertEquals(WalletItem.NO_BARCODE, Barcodes.guess(""))
    }

    @Test
    fun formatNamesFromEveryApp() {
        assertEquals("QR_CODE", Barcodes.normalise("PKBarcodeFormatQR"))
        assertEquals("PDF_417", Barcodes.normalise("PKBarcodeFormatPDF417"))
        assertEquals("CODE_128", Barcodes.normalise("PKBarcodeFormatCode128"))
        assertEquals("ITF", Barcodes.normalise("PKBarcodeFormatI2of5"))
        assertEquals("EAN_13", Barcodes.normalise("EAN_13"))
        assertEquals("EAN_13", Barcodes.normalise("ean-13"))
        assertEquals(WalletItem.NO_BARCODE, Barcodes.normalise("something else"))
    }

    @Test
    fun badNumbersForAFormatAreRefused() {
        assertFalse(Barcodes.canDraw("ABC", "EAN_13"))
        assertTrue(Barcodes.canDraw("9300601482214", "EAN_13"))
        assertNull(Barcodes.encode("123", WalletItem.NO_BARCODE, 100, 100))
    }

    // ------------------------------------------------------------------ passes

    private fun utf16(s: String) = byteArrayOf(0xFF.toByte(), 0xFE.toByte()) + s.toByteArray(Charsets.UTF_16LE)

    private val boardingJson = """
        {
          "formatVersion": 1,
          "passTypeIdentifier": "pass.example.coralair",
          "serialNumber": "CA412-14C",
          "teamIdentifier": "ABC",
          "organizationName": "Coral Air",
          "description": "boarding_desc",
          "logoText": "Coral Air",
          "foregroundColor": "rgb(255, 255, 255)",
          "backgroundColor": "rgb(22, 54, 92)",
          "labelColor": "#FF8F6B",
          "relevantDate": "2026-12-05T07:05+10:00",
          "webServiceURL": "https://passes.example.com/",
          "authenticationToken": "abcdefghijklmnop",
          "barcodes": [
            { "format": "PKBarcodeFormatQR", "message": "M1TAYLOR/SAM ECA412 TSVBNE", "messageEncoding": "iso-8859-1", "altText": "CA412 14C" }
          ],
          "boardingPass": {
            "transitType": "PKTransitTypeAir",
            "headerFields": [ { "key": "gate", "label": "gate_label", "value": "4" } ],
            "primaryFields": [
              { "key": "origin", "label": "Canberra", "value": "TSV" },
              { "key": "destination", "label": "Brisbane", "value": "BNE" }
            ],
            "secondaryFields": [ { "key": "boards", "label": "Boards", "value": "2026-12-05T07:05+10:00", "timeStyle": "PKDateStyleShort" } ],
            "auxiliaryFields": [ { "key": "seat", "label": "Seat", "value": "14C" }, { "key": "empty", "label": "Nothing", "value": "" } ],
            "backFields": [ { "key": "terms", "label": "Terms", "value": "Be at the gate 20 minutes early." } ]
          }
        }
    """.trimIndent()

    private fun boardingPass(): ByteArray = PkPass.zip(mapOf(
        "pass.json" to boardingJson.toByteArray(),
        "en.lproj/pass.strings" to utf16("\"boarding_desc\" = \"Boarding pass\";\n\"gate_label\" = \"Gate\";\n"),
        "logo.png" to byteArrayOf(1, 2, 3),
        "logo@2x.png" to byteArrayOf(4, 5, 6),
        "manifest.json" to "{}".toByteArray(),
    ))

    @Test
    fun readsABoardingPass() {
        val p = PkPass.parse(boardingPass(), "en")
        assertEquals("boardingPass", p.style)
        assertTrue(p.isTicket)
        assertEquals("Coral Air TSV → BNE", p.title)
        assertEquals("Boarding pass", p.description)
        assertEquals("M1TAYLOR/SAM ECA412 TSVBNE", p.message)
        assertEquals("QR_CODE", p.format)
        assertEquals("CA412 14C", p.altText)
        assertEquals(0xFF16365C.toInt(), p.background)
        assertEquals(0xFFFFFFFF.toInt(), p.foreground)
        assertEquals(0xFFFF8F6B.toInt(), p.label)
        assertEquals(java.time.OffsetDateTime.parse("2026-12-05T07:05+10:00").toInstant().toEpochMilli(), p.relevant)
        assertEquals("Gate", p.header.single().label)
        assertEquals(listOf("Seat"), p.auxiliary.map { it.label }) // the empty one is left out
        assertEquals("Be at the gate 20 minutes early.", p.back.single().value)
        assertTrue(p.canUpdate)
        assertEquals("https://passes.example.com", p.webService)
        assertArrayEquals("the sharper logo wins", byteArrayOf(4, 5, 6), p.images["logo"])
        val item = PkPass.toItem(p, "x.pkpass")
        assertEquals(WalletItem.PASS, item.kind)
        assertEquals("Tickets", item.group)
        assertEquals("CA412 14C", item.caption)
        assertEquals(0xFF16365C.toInt(), item.colour)
    }

    @Test
    fun aStoreCardPassActsLikeACard() {
        val json = """{"formatVersion":1,"serialNumber":"1","organizationName":"FreshMart","description":"Rewards","logoText":"FreshMart Rewards",
            "barcode":{"format":"PKBarcodeFormatCode128","message":"9300601482214"},"storeCard":{"primaryFields":[{"key":"b","label":"Points","value":1240}]}}"""
        val p = PkPass.parse(PkPass.zip(mapOf("pass.json" to json.toByteArray())))
        assertFalse(p.isTicket)
        assertEquals("FreshMart Rewards", p.title)
        assertEquals("CODE_128", p.format)
        assertEquals("1240", p.primary.single().value)
        assertFalse(p.canUpdate)
        assertEquals(WalletItem.CARD, PkPass.toItem(p, "").kind)
    }

    @Test
    fun notAPassIsRefused() {
        try {
            PkPass.parse(PkPass.zip(mapOf("hello.txt" to "hi".toByteArray())))
            fail("should refuse")
        } catch (_: PkPass.NotAPass) {
        }
    }

    @Test
    fun bundlesAndPassAndroidFoldersSplitIntoPasses() {
        val one = boardingPass()
        val bundle = PkPass.zip(mapOf("a.pkpass" to one, "b.pkpass" to one))
        assertEquals(2, PkPass.splitBundle(bundle).size)
        val folders = PkPass.zip(mapOf("p1/pass.json" to boardingJson.toByteArray(), "p1/logo.png" to byteArrayOf(1), "p2/pass.json" to boardingJson.toByteArray()))
        val split = PkPass.splitBundle(folders)
        assertEquals(2, split.size)
        assertEquals("Coral Air TSV → BNE", PkPass.parse(split[0], "en").title.replace("boarding_desc", ""))
        assertEquals(1, PkPass.splitBundle(one).size)
    }

    @Test
    fun coloursAndDates() {
        assertEquals(0xFF102030.toInt(), PkPass.colour("rgb(16,32,48)"))
        assertEquals(0xFF102030.toInt(), PkPass.colour("rgba(16, 32, 48, 0.5)"))
        assertEquals(0xFF102030.toInt(), PkPass.colour("#102030"))
        assertNull(PkPass.colour(""))
        assertNotNull(PkPass.date("2026-12-05T07:05:00Z"))
        assertNotNull(PkPass.date("2026-12-05T07:05+1000"))
        assertNull(PkPass.date("next Friday"))
    }

    // ------------------------------------------------------------------ Catima

    private val cards = listOf(
        Outgoing(WalletItem(name = "FreshMart Rewards", number = "9300601482214", format = "EAN_13", group = "Shopping", note = "Tuesdays, \"double\" points,\nlinked",
            balance = "1240", unit = "points", starred = true, colour = 0xFF2F7D4A.toInt(), expiry = 1_800_000_000_000, used = 1_764_000_000_000), front = byteArrayOf(9, 8, 7)),
        Outgoing(WalletItem(name = "Fuel Plus", number = "FP-0042", shown = "0042", format = "CODE_128", group = "Fuel", balance = "12.50", unit = "AUD")),
        Outgoing(WalletItem(name = "Library", number = "", archived = true)),
    )

    private fun checkCatima(back: List<Incoming>) {
        assertEquals(3, back.size)
        val a = back[0].item
        assertEquals("FreshMart Rewards", a.name)
        assertEquals("9300601482214", a.number)
        assertEquals("EAN_13", a.format)
        assertEquals("Shopping", a.group)
        assertEquals("Tuesdays, \"double\" points,\nlinked", a.note)
        assertEquals("1240", a.balance)
        assertTrue(a.starred)
        assertEquals(0xFF2F7D4A.toInt(), a.colour)
        assertEquals(1_800_000_000_000, a.expiry)
        assertEquals(1_764_000_000_000, a.used)
        assertArrayEquals(byteArrayOf(9, 8, 7), back[0].front)
        val b = back[1].item
        assertEquals("FP-0042", b.number)
        assertEquals("0042", b.shown)
        assertEquals("12.50", b.balance)
        assertEquals("AUD", b.unit)
        assertEquals("Fuel", b.group)
        assertTrue(back[2].item.archived)
    }

    @Test
    fun catimaBackupsGoBothWays() {
        checkCatima(CatimaFormat.read(CatimaFormat.write(cards)))
    }

    @Test
    fun catimaBackupsWithAPassword() {
        val bytes = CatimaFormat.write(cards, "hunter2".toCharArray())
        try {
            CatimaFormat.read(bytes)
            fail("should ask for the password")
        } catch (_: CatimaFormat.NeedsPassword) {
        }
        try {
            CatimaFormat.read(bytes, "wrong".toCharArray())
            fail("should refuse the wrong password")
        } catch (_: CatimaFormat.NeedsPassword) {
        }
        checkCatima(CatimaFormat.read(bytes, "hunter2".toCharArray()))
        assertEquals(Sniff.Kind.CATIMA, Sniff.kind(bytes, "catima.zip", null))
    }

    @Test
    fun readsACatimaCsvWrittenByCatima() {
        // as Catima 2.x writes it: version, groups, cards, card-group pairs
        val csv = "2\r\n\r\n_id\r\nShops\r\n\r\n" +
            "_id,store,note,validfrom,expiry,balance,balancetype,cardid,barcodeid,barcodetype,barcodeencoding,headercolor,starstatus,lastused,archive\r\n" +
            "1,Hardware Barn,\"two\r\n\r\nblank lines\",,,0,,2004118833210,,CODE_128,ISO-8859-1,-1950940,0,1764000000,0\r\n" +
            "2,Gym,,,,,,G-77,,,,,1,0,1\r\n\r\ncardId,groupId\r\n1,Shops\r\n"
        val back = CatimaFormat.read(csv.toByteArray())
        assertEquals(2, back.size)
        assertEquals("Hardware Barn", back[0].item.name)
        assertEquals("two\n\nblank lines", back[0].item.note.replace("\r", ""))
        assertEquals("", back[0].item.balance)
        assertEquals("CODE_128", back[0].item.format)
        assertEquals("Shops", back[0].item.group)
        assertEquals(-1950940, back[0].item.colour)
        assertEquals(1_764_000_000_000, back[0].item.used)
        assertEquals(WalletItem.NO_BARCODE, back[1].item.format)
        assertTrue(back[1].item.starred && back[1].item.archived)
    }

    @Test
    fun readsAnOldCatimaVersionOneCsv() {
        val csv = "_id,store,note,cardid,barcodetype\r\n1,Old Shop,,12345,QR_CODE\r\n"
        val back = CatimaFormat.read(csv.toByteArray())
        assertEquals("Old Shop", back.single().item.name)
        assertEquals("QR_CODE", back.single().item.format)
    }

    // ------------------------------------------------------------------ CSV and our own backup

    @Test
    fun spreadsheetsGoBothWays() {
        val back = CardCsv.read(String(CardCsv.write(cards.map { it.item })))
        assertEquals(3, back.size)
        assertEquals("FreshMart Rewards", back[0].item.name)
        assertEquals("EAN_13", back[0].item.format)
        assertEquals(0xFF2F7D4A.toInt(), back[0].item.colour)
        assertTrue(back[0].item.starred)
        assertEquals("0042", back[1].item.shown)
        assertEquals(WalletItem.NO_BARCODE, back[2].item.format)
    }

    @Test
    fun otherAppsSpreadsheetsGuessTheBarcode() {
        val back = CardCsv.read("Store,Card Number,Notes\nCafe,9300601482214,coffee\nVideo,ABC 1,\n")
        assertEquals("EAN_13", back[0].item.format)
        assertEquals("coffee", back[0].item.note)
        assertEquals("CODE_128", back[1].item.format)
    }

    @Test
    fun ourBackupKeepsEverything() {
        val pass = boardingPass()
        val withPass = cards + Outgoing(PkPass.toItem(PkPass.parse(pass, "en"), "p.pkpass"), pass = pass)
        val zipped = WalletBackup.write(withPass)
        assertEquals(Sniff.Kind.WALLET_BACKUP, Sniff.kind(zipped, "x.zip", null))
        val back = WalletBackup.read(PkPass.unzip(zipped))
        assertEquals(4, back.size)
        assertEquals(cards[0].item.name, back[0].item.name)
        assertEquals(cards[0].item.id, back[0].item.id)
        assertArrayEquals(byteArrayOf(9, 8, 7), back[0].front)
        assertArrayEquals(pass, back[3].pass)
        assertEquals(WalletItem.PASS, back[3].item.kind)
        assertTrue(back.all { it.item.dirty && it.item.rev == 0L })
    }

    @Test
    fun sniffsWhatAFileIs() {
        assertEquals(Sniff.Kind.PASS, Sniff.kind(boardingPass(), "x.pkpass", null))
        assertEquals(Sniff.Kind.PASS_BUNDLE, Sniff.kind(PkPass.zip(mapOf("a.pkpass" to boardingPass())), "x.pkpasses", null))
        assertEquals(Sniff.Kind.CATIMA, Sniff.kind(CatimaFormat.write(cards), "catima.zip", null))
        assertEquals(Sniff.Kind.CSV, Sniff.kind("Name,Number\nA,1\n".toByteArray(), "cards.csv", "text/csv"))
        assertEquals(Sniff.Kind.PDF, Sniff.kind("%PDF-1.7 ...".toByteArray(), "ticket.pdf", null))
        assertEquals(Sniff.Kind.IMAGE, Sniff.kind(byteArrayOf(1, 2, 3), "shot.png", "image/png"))
    }

    // ------------------------------------------------------------------ the item itself

    @Test
    fun itemsRoundTripThroughJson() {
        val a = WalletItem(kind = WalletItem.PASS, name = "Home game", number = "X", format = "QR_CODE", whenAt = 123, where = "Bay 112", share = "household:view", owner = "p2", rev = 7, dirty = false)
        val b = WalletItem.fromJson(a.toJson())
        assertEquals(a, b)
        val server = a.serverData()
        val c = WalletItem.fromJson(server, a.id)
        assertEquals(a.name, c.name)
        assertEquals(a.whenAt, c.whenAt)
        assertEquals("#5C3A21", (server["colour"] as kotlinx.serialization.json.JsonPrimitive).content)
    }

    @Test
    fun idCardsAreNeverShared() {
        val o = Json.parseToJsonElement("""{"id":"x","kind":"id","name":"Licence","shared":true}""") as JsonObject
        assertFalse(WalletItem.fromJson(o).shared)
    }

    @Test
    fun idCardsFromTheServerStayPrivate() {
        // a server copy saying it's shared (an old server, or a changed record) can't make an ID card shared here
        val data = Json.parseToJsonElement("""{"kind":"id","name":"Licence","number":"123","share":"household"}""") as JsonObject
        val i = WalletItem.fromJson(data, "dev_abcdefgh.w1")
        assertTrue(i.isId)
        assertEquals("private", i.share)
        assertEquals("dev_abcdefgh.w1", i.id)
    }

    // ------------------------------------------------------------------ files that try to run the phone out of memory

    private fun zipOf(entries: Sequence<Pair<String, ByteArray>>): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        java.util.zip.ZipOutputStream(out).use { z ->
            entries.forEach { (n, d) ->
                z.putNextEntry(java.util.zip.ZipEntry(n))
                z.write(d)
                z.closeEntry()
            }
        }
        return out.toByteArray()
    }

    @Test
    fun aCatimaBackupThatUnpacksHugeIsRefused() {
        // 40 MB of zeros, which squeezes into well under a megabyte, against a 30 MB limit (the real limit is 200 MB:
        // the same check, without the test needing that much memory)
        val chunk = ByteArray(1024 * 1024)
        val out = java.io.ByteArrayOutputStream()
        java.util.zip.ZipOutputStream(out).use { z ->
            z.putNextEntry(java.util.zip.ZipEntry("catima.csv"))
            z.write("2\r\n".toByteArray())
            z.closeEntry()
            z.putNextEntry(java.util.zip.ZipEntry("card_1_front.png"))
            repeat(40) { z.write(chunk) }
            z.closeEntry()
        }
        val bomb = out.toByteArray()
        assertTrue(bomb.size < 1024 * 1024)
        try {
            CatimaFormat.unzip(bomb, null, limit = 30L * 1024 * 1024)
            fail("a backup bigger than the limit should be refused")
        } catch (_: java.io.IOException) {
        }
    }

    @Test
    fun aZipWithTooManyFilesIsRefused() {
        val many = zipOf((0..20_001).asSequence().map { "f$it.png" to byteArrayOf(1) })
        try {
            PkPass.unzip(many)
            fail("20,000 files should be refused")
        } catch (_: PkPass.NotAPass) {
        }
        try {
            CatimaFormat.unzip(many, null)
            fail("20,000 files should be refused")
        } catch (_: IllegalArgumentException) {
        }
    }
}
