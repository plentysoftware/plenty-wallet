package org.plentysoftware.wallet

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import net.lingala.zip4j.io.inputstream.ZipInputStream as Zip4jIn
import net.lingala.zip4j.io.outputstream.ZipOutputStream as Zip4jOut
import net.lingala.zip4j.model.ZipParameters
import net.lingala.zip4j.model.enums.AesKeyStrength
import net.lingala.zip4j.model.enums.EncryptionMethod
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.math.BigDecimal

/** A card coming in from a file, with its pictures and pass (as bytes; the store saves them). */
class Incoming(
    val item: WalletItem,
    val front: ByteArray? = null,
    val back: ByteArray? = null,
    val pass: ByteArray? = null,
)

/** A card going out to a file, with its pictures and pass read from the phone's storage. */
class Outgoing(
    val item: WalletItem,
    val front: ByteArray? = null,
    val back: ByteArray? = null,
    val pass: ByteArray? = null,
)

/** Plain RFC 4180 CSV: commas, quotes doubled, line breaks inside quotes. */
object Csv {
    /** The rows of a CSV file. A blank line is an empty row (Catima's files use them to split their parts). */
    fun parse(text: String): List<List<String>> {
        val rows = ArrayList<List<String>>()
        var row = ArrayList<String>()
        val cell = StringBuilder()
        var quoted = false
        var i = 0
        val t = text.removePrefix("﻿")
        var rowHasContent = false
        while (i < t.length) {
            val c = t[i]
            if (quoted) {
                if (c == '"') {
                    if (i + 1 < t.length && t[i + 1] == '"') { cell.append('"'); i++ } else quoted = false
                } else cell.append(c)
            } else when (c) {
                '"' -> { quoted = true; rowHasContent = true }
                ',' -> { row.add(cell.toString()); cell.clear(); rowHasContent = true }
                '\r' -> {}
                '\n' -> {
                    if (rowHasContent || cell.isNotEmpty()) row.add(cell.toString())
                    rows.add(row)
                    row = ArrayList(); cell.clear(); rowHasContent = false
                }
                else -> { cell.append(c); rowHasContent = true }
            }
            i++
        }
        if (rowHasContent || cell.isNotEmpty()) {
            row.add(cell.toString())
            rows.add(row)
        }
        return rows
    }

    fun cell(v: String): String = if (v.any { it == ',' || it == '"' || it == '\n' || it == '\r' }) "\"" + v.replace("\"", "\"\"") + "\"" else v

    fun line(vararg cells: Any?): String = cells.joinToString(",") { cell(it?.toString() ?: "") } + "\r\n"
}

/** Catima's backups: a .zip (with or without a password) holding catima.csv and card_<id>_front.png and so on. */
object CatimaFormat {
    class NeedsPassword : Exception("This backup has a password")

    /**
     * The most a Catima backup unpacks to (the same as the most any file brought in can be: everything is held in
     * memory while it's read), and the most files in it (thousands of cards with two photos each).
     */
    private const val MAX_UNZIPPED = org.plentysoftware.share.PlentyFiles.MAX_BYTES
    private const val MAX_FILES = 20_000

    fun isZip(b: ByteArray) = b.size > 4 && b[0] == 'P'.code.toByte() && b[1] == 'K'.code.toByte()

    /** Every file in a zip, opening it with [password] if it has one. */
    fun unzip(bytes: ByteArray, password: CharArray?, limit: Long = MAX_UNZIPPED): Map<String, ByteArray> {
        val out = LinkedHashMap<String, ByteArray>()
        var total = 0L
        try {
            Zip4jIn(ByteArrayInputStream(bytes), password).use { z ->
                while (true) {
                    val e = z.nextEntry ?: break
                    if (e.isDirectory) continue
                    if (e.isEncrypted && (password == null || password.isEmpty())) throw NeedsPassword()
                    if (out.size >= MAX_FILES) throw IllegalArgumentException("too many files")
                    // a small zip can unpack into gigabytes: no more than a real backup holds, so the phone can't
                    // run out of memory
                    val data = org.plentysoftware.share.PlentyFiles.readLimited(z, limit - total)
                    total += data.size
                    out[e.fileName.substringAfterLast('/')] = data
                }
            }
        } catch (e: net.lingala.zip4j.exception.ZipException) {
            if (e.type == net.lingala.zip4j.exception.ZipException.Type.WRONG_PASSWORD || password == null) throw NeedsPassword()
            throw e
        }
        return out
    }

    fun read(bytes: ByteArray, password: CharArray? = null): List<Incoming> {
        if (!isZip(bytes)) return readCsv(PkPass.text(bytes), emptyMap())
        val files = unzip(bytes, password)
        val csv = files["catima.csv"] ?: files.entries.firstOrNull { it.key.endsWith(".csv") }?.value ?: throw IllegalArgumentException("not a Catima backup")
        return readCsv(PkPass.text(csv), files)
    }

    fun readCsv(text: String, images: Map<String, ByteArray>): List<Incoming> {
        val rows = Csv.parse(text)
        if (rows.isEmpty()) return emptyList()
        val version = rows[0].firstOrNull()?.trim()
        // version 2: "2", blank, groups, blank, cards, blank, card-group pairs
        val parts = ArrayList<List<List<String>>>()
        if (version == "2") {
            var current = ArrayList<List<String>>()
            rows.drop(1).forEach { r ->
                if (r.isEmpty() || r.all { it.isEmpty() }) {
                    if (current.isNotEmpty()) parts.add(current)
                    current = ArrayList()
                } else current.add(r)
            }
            if (current.isNotEmpty()) parts.add(current)
        } else {
            parts.add(rows.filter { it.isNotEmpty() })
        }
        val cardPart = parts.firstOrNull { it.firstOrNull()?.contains("store") == true } ?: return emptyList()
        val groupPairs = parts.firstOrNull { it.firstOrNull()?.map { h -> h.lowercase() }?.containsAll(listOf("cardid", "groupid")) == true }
        val groupOf = HashMap<String, String>()
        groupPairs?.drop(1)?.forEach { r -> if (r.size >= 2) groupOf.putIfAbsent(r[0], r[1]) }

        val head = cardPart[0]
        fun col(r: List<String>, name: String) = head.indexOf(name).takeIf { it >= 0 }?.let { r.getOrNull(it) }?.trim().orEmpty()
        return cardPart.drop(1).mapNotNull { r ->
            val id = col(r, "_id")
            val name = col(r, "store").ifEmpty { return@mapNotNull null }
            val cardId = col(r, "cardid")
            val barcodeId = col(r, "barcodeid")
            val number = barcodeId.ifEmpty { cardId }.takeIf { it != "-" }.orEmpty()
            val balance = col(r, "balance").let { b -> if (b.isEmpty() || b.toBigDecimalOrNull()?.signum() == 0) "" else b }
            val unit = col(r, "balancetype").ifEmpty { if (balance.isNotEmpty()) "points" else "" }
            val lastUsed = col(r, "lastused").toLongOrNull() ?: 0
            Incoming(
                WalletItem(
                    name = name,
                    number = number,
                    shown = if (barcodeId.isNotEmpty() && barcodeId != cardId) cardId else "",
                    format = col(r, "barcodetype").let { if (it.isEmpty()) WalletItem.NO_BARCODE else Barcodes.normalise(it) },
                    colour = col(r, "headercolor").toLongOrNull()?.toInt() ?: WalletItem.COLOURS[Math.floorMod(name.hashCode(), WalletItem.COLOURS.size)],
                    note = col(r, "note"),
                    balance = balance,
                    unit = unit,
                    from = col(r, "validfrom").toLongOrNull(),
                    expiry = col(r, "expiry").toLongOrNull(),
                    starred = col(r, "starstatus") == "1",
                    archived = col(r, "archive") == "1",
                    group = groupOf[id].orEmpty(),
                    // Catima keeps when you last used a card in seconds
                    used = if (lastUsed in 1 until 100_000_000_000L) lastUsed * 1000 else lastUsed,
                ),
                front = images["card_${id}_front.png"] ?: images["card_${id}_front.jpg"],
                back = images["card_${id}_back.png"] ?: images["card_${id}_back.jpg"],
            )
        }
    }

    /** A Catima backup (version 2) of these cards, with their photos, and a password if one's given. */
    fun write(cards: List<Outgoing>, password: CharArray? = null): ByteArray {
        val groups = cards.map { it.item.group }.filter { it.isNotEmpty() }.distinct()
        val sb = StringBuilder()
        sb.append(Csv.line("2")).append("\r\n")
        sb.append(Csv.line("_id"))
        groups.forEach { sb.append(Csv.line(it)) }
        sb.append("\r\n")
        sb.append(Csv.line("_id", "store", "note", "validfrom", "expiry", "balance", "balancetype", "cardid", "barcodeid", "barcodetype", "barcodeencoding", "headercolor", "starstatus", "lastused", "archive"))
        cards.forEachIndexed { i, o ->
            val c = o.item
            val printed = c.shown.ifEmpty { c.number }.ifEmpty { "-" }
            val balance = c.balance.replace(",", "").trim().toBigDecimalOrNull() ?: BigDecimal.ZERO
            val currency = c.unit.takeIf { it.length == 3 && it.all { ch -> ch.isUpperCase() } }.orEmpty()
            val note = if (c.balance.isNotEmpty() && c.balance.replace(",", "").toBigDecimalOrNull() == null) listOf(c.note, "Balance: ${c.balance} ${c.unit}".trim()).filter { it.isNotEmpty() }.joinToString("\n") else c.note
            sb.append(Csv.line(
                i + 1, c.name, note, c.from ?: "", c.expiry ?: "", balance.toPlainString(), currency, printed,
                if (c.number.isNotEmpty() && c.number != printed) c.number else "",
                if (c.format == WalletItem.NO_BARCODE) "" else c.format,
                if (c.number.any { it.code > 255 }) "UTF-8" else "ISO-8859-1",
                c.colour, if (c.starred) 1 else 0, c.used / 1000, if (c.archived) 1 else 0,
            ))
        }
        sb.append("\r\n")
        sb.append(Csv.line("cardId", "groupId"))
        cards.forEachIndexed { i, o -> if (o.item.group.isNotEmpty()) sb.append(Csv.line(i + 1, o.item.group)) }

        val out = ByteArrayOutputStream()
        val protect = password != null && password.isNotEmpty()
        (if (protect) Zip4jOut(out, password) else Zip4jOut(out)).use { z ->
            fun put(name: String, data: ByteArray) {
                z.putNextEntry(ZipParameters().apply {
                    fileNameInZip = name
                    if (protect) {
                        isEncryptFiles = true
                        encryptionMethod = EncryptionMethod.AES
                        aesKeyStrength = AesKeyStrength.KEY_STRENGTH_256
                    }
                })
                z.write(data)
                z.closeEntry()
            }
            put("catima.csv", sb.toString().toByteArray())
            cards.forEachIndexed { i, o ->
                o.front?.let { put("card_${i + 1}_front.png", it) }
                o.back?.let { put("card_${i + 1}_back.png", it) }
            }
        }
        return out.toByteArray()
    }
}

/** A spreadsheet of cards, one a row, for anyone's own lists (and other apps that export CSV). */
object CardCsv {
    private val HEAD = listOf("Name", "Number", "Barcode", "Shown as", "Group", "Note", "Balance", "Unit", "Valid from", "Expires", "Colour", "Starred")

    fun write(cards: List<WalletItem>): ByteArray {
        val sb = StringBuilder(Csv.line(*HEAD.toTypedArray()))
        val day = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US)
        cards.forEach { c ->
            sb.append(Csv.line(c.name, c.number, if (c.format == WalletItem.NO_BARCODE) "" else c.format, c.shown, c.group, c.note, c.balance, c.unit,
                c.from?.let { day.format(java.util.Date(it)) }, c.expiry?.let { day.format(java.util.Date(it)) }, WalletItem.hex(c.colour), if (c.starred) "yes" else ""))
        }
        return sb.toString().toByteArray()
    }

    /**
     * Cards from a CSV with a header row. Takes ours and the usual names other apps use (name/store/title,
     * number/card number/code/barcode value, type/format...).
     */
    fun read(text: String): List<Incoming> {
        val rows = Csv.parse(text).filter { it.isNotEmpty() && it.any { c -> c.isNotBlank() } }
        if (rows.size < 2) return emptyList()
        val head = rows[0].map { it.trim().lowercase() }
        fun find(vararg names: String) = names.firstNotNullOfOrNull { n -> head.indexOf(n).takeIf { it >= 0 } }
        val name = find("name", "store", "title", "card name", "merchant") ?: return emptyList()
        val number = find("number", "card number", "cardid", "code", "barcode value", "value", "barcodeid")
        val format = find("barcode", "format", "type", "barcode type", "barcodetype")
        val shown = find("shown as", "printed")
        val group = find("group", "category", "folder")
        val note = find("note", "notes", "description")
        val balance = find("balance", "points")
        val unit = find("unit", "currency", "balancetype")
        val from = find("valid from", "validfrom", "start")
        val expiry = find("expires", "expiry", "expiration", "valid until")
        val colour = find("colour", "color", "headercolor")
        val starred = find("starred", "favourite", "favorite")
        fun date(s: String?): Long? {
            val t = s?.trim().orEmpty()
            if (t.isEmpty()) return null
            t.toLongOrNull()?.let { return it }
            for (p in listOf("yyyy-MM-dd", "dd/MM/yyyy", "d/M/yyyy")) {
                try { return java.text.SimpleDateFormat(p, java.util.Locale.US).apply { isLenient = false }.parse(t)?.time } catch (_: Exception) {}
            }
            return null
        }
        return rows.drop(1).mapNotNull { r ->
            fun at(i: Int?) = i?.let { r.getOrNull(it) }?.trim().orEmpty()
            val n = at(name).ifEmpty { return@mapNotNull null }
            val num = at(number)
            val f = at(format).let { if (it.isEmpty()) Barcodes.guess(num) else Barcodes.normalise(it) }
            Incoming(WalletItem(
                name = n, number = num, format = if (num.isEmpty()) WalletItem.NO_BARCODE else f, shown = at(shown), group = at(group), note = at(note),
                balance = at(balance), unit = at(unit), from = date(at(from)), expiry = date(at(expiry)),
                colour = WalletItem.parseColour(at(colour)) ?: at(colour).toLongOrNull()?.toInt() ?: WalletItem.COLOURS[Math.floorMod(n.hashCode(), WalletItem.COLOURS.size)],
                starred = at(starred).lowercase() in setOf("yes", "true", "1", "y"),
            ))
        }
    }
}

/** Plenty Wallet's own backup: wallet.json and each card's files, in a .zip. */
object WalletBackup {
    private val json = Json { ignoreUnknownKeys = true; prettyPrint = true }

    fun write(cards: List<Outgoing>): ByteArray {
        val files = LinkedHashMap<String, ByteArray>()
        val list = buildJsonArray {
            cards.forEach { o ->
                val c = o.item
                add(buildJsonObject {
                    c.toJson(withSync = false).forEach { (k, v) -> if (k !in setOf("frontFile", "backFile", "passFile", "front", "back", "pass")) put(k, v) }
                    o.front?.let { files["files/${c.id}-front"] = it; put("frontFile", "files/${c.id}-front") }
                    o.back?.let { files["files/${c.id}-back"] = it; put("backFile", "files/${c.id}-back") }
                    o.pass?.let { files["files/${c.id}.pkpass"] = it; put("passFile", "files/${c.id}.pkpass") }
                })
            }
        }
        val all = LinkedHashMap<String, ByteArray>()
        all["wallet.json"] = json.encodeToString(JsonObject.serializer(), buildJsonObject { put("app", "wallet"); put("version", 1); put("cards", list) }).toByteArray()
        all.putAll(files)
        return PkPass.zip(all)
    }

    fun isBackup(files: Map<String, ByteArray>) = "wallet.json" in files

    fun read(files: Map<String, ByteArray>): List<Incoming> {
        val root = json.parseToJsonElement(PkPass.text(files.getValue("wallet.json"))) as JsonObject
        val cards = root["cards"] as? JsonArray ?: return emptyList()
        return cards.mapNotNull { e ->
            val o = e as? JsonObject ?: return@mapNotNull null
            fun file(k: String) = (o[k] as? JsonPrimitive)?.contentOrNull?.let { files[it] }
            val item = WalletItem.fromJson(o).copy(front = "", back = "", pass = "", frontHash = "", backHash = "", passHash = "", owner = "", rev = 0, dirty = true, deleted = false)
            Incoming(item, file("frontFile"), file("backFile"), file("passFile"))
        }
    }
}

/** Which kind of file someone handed us, so Import can do the right thing with it. */
object Sniff {
    enum class Kind { PASS, PASS_BUNDLE, WALLET_BACKUP, CATIMA, CSV, PDF, IMAGE, UNKNOWN }

    fun kind(bytes: ByteArray, name: String?, mime: String?): Kind {
        val n = name.orEmpty().lowercase()
        val m = mime.orEmpty().lowercase()
        if (bytes.size > 4 && String(bytes, 0, 4, Charsets.ISO_8859_1) == "%PDF") return Kind.PDF
        if (m.startsWith("image/") || n.endsWith(".png") || n.endsWith(".jpg") || n.endsWith(".jpeg") || n.endsWith(".webp")) return Kind.IMAGE
        if (CatimaFormat.isZip(bytes)) {
            val names = try {
                java.util.zip.ZipInputStream(ByteArrayInputStream(bytes)).use { z ->
                    generateSequence { z.nextEntry }.map { it.name }.toList()
                }
            } catch (_: Exception) {
                // a password-protected zip that Java can't list: Catima's
                return Kind.CATIMA
            }
            return when {
                "pass.json" in names -> Kind.PASS
                "wallet.json" in names -> Kind.WALLET_BACKUP
                names.any { it.endsWith("catima.csv") } -> Kind.CATIMA
                names.any { it.endsWith(".pkpass", true) || it.endsWith("/pass.json") } -> Kind.PASS_BUNDLE
                names.any { it.endsWith(".csv") } -> Kind.CATIMA
                else -> Kind.UNKNOWN
            }
        }
        val start = PkPass.text(bytes.copyOf(minOf(bytes.size, 200))).trimStart()
        if (start.startsWith("2\r") || start.startsWith("2\n")) return Kind.CATIMA
        if (n.endsWith(".csv") || m.contains("csv") || start.contains(",")) return if (start.lowercase().startsWith("_id,") || start.contains("store,")) Kind.CATIMA else Kind.CSV
        return Kind.UNKNOWN
    }
}
