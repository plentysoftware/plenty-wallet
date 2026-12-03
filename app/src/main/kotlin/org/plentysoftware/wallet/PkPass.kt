package org.plentysoftware.wallet

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.OffsetDateTime
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.time.format.FormatStyle
import java.util.Locale
import java.util.zip.ZipEntry
import java.util.zip.ZipInputStream
import java.util.zip.ZipOutputStream

/**
 * Reads Apple Wallet passes (.pkpass): boarding passes, event tickets, coupons, store cards. A .pkpass is a zip with
 * pass.json (what the pass says), its pictures, and translations in en.lproj/pass.strings and the like. Some of
 * this follows FossWallet's PassParser (GPL-3.0, SeineEloquenz), rewritten for Plenty Wallet.
 */
object PkPass {
    data class Field(val key: String, val label: String, val value: String)

    data class Pass(
        val style: String,
        val organisation: String,
        val description: String,
        val logoText: String,
        val serial: String,
        val typeId: String,
        val message: String,
        val format: String,
        val altText: String,
        val background: Int?,
        val foreground: Int?,
        val label: Int?,
        val relevant: Long?,
        val expires: Long?,
        val voided: Boolean,
        val webService: String,
        val authToken: String,
        val transit: String,
        val header: List<Field>,
        val primary: List<Field>,
        val secondary: List<Field>,
        val auxiliary: List<Field>,
        val back: List<Field>,
        val images: Map<String, ByteArray>,
        val locations: List<String>,
    ) {
        /** What to call it in the wallet: the event or route, or the shop. */
        val title: String
            get() = when (style) {
                "boardingPass" -> {
                    val from = primary.getOrNull(0)?.value.orEmpty()
                    val to = primary.getOrNull(1)?.value.orEmpty()
                    val who = logoText.ifEmpty { organisation }
                    if (from.isNotEmpty() && to.isNotEmpty()) "$who $from → $to".trim() else description.ifEmpty { who }
                }
                "eventTicket" -> primary.firstOrNull()?.value?.takeIf { it.isNotBlank() } ?: description.ifEmpty { organisation }
                else -> logoText.ifEmpty { organisation }.ifEmpty { description }
            }.take(80)

        /** A pass that's a ticket or boarding pass (rather than a store card or coupon, which act like cards). */
        val isTicket get() = style == "boardingPass" || style == "eventTicket"
        val canUpdate get() = webService.startsWith("https://") && authToken.isNotEmpty() && typeId.isNotEmpty() && serial.isNotEmpty()
        val allFields get() = header + primary + secondary + auxiliary
    }

    class NotAPass(message: String) : Exception(message)

    private val json = Json { ignoreUnknownKeys = true; isLenient = true }
    private val IMAGE = Regex("^(?:([A-Za-z_-]+)\\.lproj/)?(logo|icon|strip|thumbnail|background|footer)(@[23]x)?\\.png$")

    /** Every file in a .pkpass (or in any zip), by name. */
    fun unzip(bytes: ByteArray, limit: Long = 30L * 1024 * 1024): Map<String, ByteArray> {
        val out = LinkedHashMap<String, ByteArray>()
        var total = 0L
        ZipInputStream(ByteArrayInputStream(bytes)).use { z ->
            while (true) {
                val e = z.nextEntry ?: break
                if (e.isDirectory) continue
                if (out.size >= 20_000) throw NotAPass("too many files")
                // only as much as is left of the limit: one huge file in the zip can't run the phone out of memory first
                val data = try {
                    org.plentysoftware.share.PlentyFiles.readLimited(z, limit - total)
                } catch (_: java.io.IOException) {
                    throw NotAPass("too big")
                }
                total += data.size
                out[e.name.removePrefix("/")] = data
            }
        }
        return out
    }

    fun zip(files: Map<String, ByteArray>): ByteArray {
        val out = ByteArrayOutputStream()
        ZipOutputStream(out).use { z ->
            files.forEach { (name, data) ->
                z.putNextEntry(ZipEntry(name))
                z.write(data)
                z.closeEntry()
            }
        }
        return out.toByteArray()
    }

    fun parse(bytes: ByteArray, language: String = Locale.getDefault().language): Pass = parseFiles(unzip(bytes), language)

    /** A pass from its files (a .pkpass unzipped, or a folder from PassAndroid's export). */
    fun parseFiles(files: Map<String, ByteArray>, language: String = Locale.getDefault().language): Pass {
        val passJson = files["pass.json"] ?: throw NotAPass("no pass.json")
        val root = try {
            json.parseToJsonElement(text(passJson)) as JsonObject
        } catch (e: Exception) {
            throw NotAPass("pass.json isn't readable")
        }
        val strings = strings(files, language)
        fun tr(s: String) = strings[s] ?: s
        fun str(o: JsonObject?, k: String) = (o?.get(k) as? JsonPrimitive)?.contentOrNull ?: ""

        val style = listOf("boardingPass", "eventTicket", "coupon", "storeCard", "generic").firstOrNull { root[it] is JsonObject } ?: "generic"
        val body = root[style] as? JsonObject
        fun fields(name: String) = (body?.get(name) as? JsonArray)?.mapNotNull { e ->
            val f = e as? JsonObject ?: return@mapNotNull null
            val value = f["value"] ?: return@mapNotNull null
            val shown = fieldValue(value, f, ::tr)
            if (shown.isBlank()) null else Field(str(f, "key"), tr(str(f, "label")), shown)
        } ?: emptyList()

        val barcode = ((root["barcodes"] as? JsonArray)?.firstOrNull { Barcodes.normalise(str(it as? JsonObject, "format")) != WalletItem.NO_BARCODE } as? JsonObject)
            ?: root["barcode"] as? JsonObject
        val images = LinkedHashMap<String, ByteArray>()
        // the best picture of each kind: this language's, then any, the sharpest first
        files.entries.mapNotNull { (name, data) -> IMAGE.matchEntire(name)?.let { Triple(it, name, data) } }
            .sortedWith(compareBy<Triple<MatchResult, String, ByteArray>> { if (it.first.groupValues[1].isEmpty() || it.first.groupValues[1] == language) 0 else 1 }
                .thenByDescending { it.first.groupValues[3] })
            .forEach { (m, _, data) -> images.putIfAbsent(m.groupValues[2], data) }

        return Pass(
            style = style,
            organisation = tr(str(root, "organizationName")),
            description = tr(str(root, "description")),
            logoText = tr(str(root, "logoText")),
            serial = str(root, "serialNumber"),
            typeId = str(root, "passTypeIdentifier"),
            message = str(barcode, "message"),
            format = Barcodes.normalise(str(barcode, "format")),
            altText = tr(str(barcode, "altText")),
            background = colour(str(root, "backgroundColor")),
            foreground = colour(str(root, "foregroundColor")),
            label = colour(str(root, "labelColor")),
            relevant = date(str(root, "relevantDate")) ?: ((root["relevantDates"] as? JsonArray)?.firstOrNull() as? JsonObject)?.let {
                date(str(it, "startDate")) ?: date(str(it, "date"))
            },
            expires = date(str(root, "expirationDate")),
            voided = (root["voided"] as? JsonPrimitive)?.contentOrNull == "true",
            webService = str(root, "webServiceURL").trimEnd('/'),
            authToken = str(root, "authenticationToken"),
            transit = str(body, "transitType").removePrefix("PKTransitType"),
            header = fields("headerFields"),
            primary = fields("primaryFields"),
            secondary = fields("secondaryFields"),
            auxiliary = fields("auxiliaryFields"),
            back = fields("backFields"),
            images = images,
            locations = (root["locations"] as? JsonArray)?.mapNotNull { tr(str(it as? JsonObject, "relevantText")).takeIf { t -> t.isNotBlank() } } ?: emptyList(),
        )
    }

    /** A field's value as people read it: dates and times in the phone's style, money with its currency. */
    private fun fieldValue(value: JsonElement, f: JsonObject, tr: (String) -> String): String {
        val raw = (value as? JsonPrimitive)?.contentOrNull ?: return ""
        val dateStyle = (f["dateStyle"] as? JsonPrimitive)?.contentOrNull
        val timeStyle = (f["timeStyle"] as? JsonPrimitive)?.contentOrNull
        if (dateStyle != null || timeStyle != null) {
            val parsed = try { OffsetDateTime.parse(raw) } catch (_: Exception) { null }
            if (parsed != null) {
                val ignoreZone = (f["ignoresTimeZone"] as? JsonPrimitive)?.contentOrNull == "true"
                val t = if (ignoreZone) parsed.toLocalDateTime() else parsed.atZoneSameInstant(ZoneId.systemDefault()).toLocalDateTime()
                fun style(s: String?) = when (s) {
                    "PKDateStyleShort" -> FormatStyle.SHORT
                    "PKDateStyleMedium" -> FormatStyle.MEDIUM
                    "PKDateStyleLong", "PKDateStyleFull" -> FormatStyle.LONG
                    else -> null
                }
                val d = style(dateStyle)
                val tm = style(timeStyle)
                return when {
                    d != null && tm != null -> t.format(DateTimeFormatter.ofLocalizedDateTime(d, FormatStyle.SHORT))
                    d != null -> t.toLocalDate().format(DateTimeFormatter.ofLocalizedDate(d))
                    tm != null -> t.toLocalTime().format(DateTimeFormatter.ofLocalizedTime(FormatStyle.SHORT))
                    else -> raw
                }
            }
        }
        val currency = (f["currencyCode"] as? JsonPrimitive)?.contentOrNull
        if (currency != null) raw.toDoubleOrNull()?.let { n ->
            return try {
                java.text.NumberFormat.getCurrencyInstance().apply { this.currency = java.util.Currency.getInstance(currency) }.format(n)
            } catch (_: Exception) {
                "$raw $currency"
            }
        }
        return tr(raw)
    }

    /** "rgb(22, 54, 92)", "rgba(...)" or "#16365C". */
    fun colour(s: String): Int? {
        val t = s.filterNot { it.isWhitespace() }
        if (t.isEmpty()) return null
        Regex("rgba?\\((\\d+),(\\d+),(\\d+)(?:,[\\d.]+)?\\)").find(t)?.let { m ->
            val (r, g, b) = m.destructured
            return (0xFF shl 24) or (r.toInt().coerceIn(0, 255) shl 16) or (g.toInt().coerceIn(0, 255) shl 8) or b.toInt().coerceIn(0, 255)
        }
        return WalletItem.parseColour(t)
    }

    /** An ISO 8601 date ("2026-12-05T07:05+10:00"), as ms. */
    fun date(s: String): Long? {
        if (s.isBlank()) return null
        return try {
            OffsetDateTime.parse(s).toInstant().toEpochMilli()
        } catch (_: Exception) {
            try {
                // some passes leave out the seconds' colon or the zone's colon
                OffsetDateTime.parse(s, DateTimeFormatter.ofPattern("yyyy-MM-dd'T'HH:mm[:ss]XX")).toInstant().toEpochMilli()
            } catch (_: Exception) {
                null
            }
        }
    }

    /** The translations for [language] (else English, else the first), from xx.lproj/pass.strings. */
    private fun strings(files: Map<String, ByteArray>, language: String): Map<String, String> {
        val all = files.keys.filter { it.endsWith(".lproj/pass.strings") }
        val pick = all.firstOrNull { it.startsWith("$language.lproj") } ?: all.firstOrNull { it.startsWith("en.lproj") } ?: all.firstOrNull() ?: return emptyMap()
        val out = HashMap<String, String>()
        val line = Regex("\"((?:[^\"\\\\]|\\\\.)*)\"\\s*=\\s*\"((?:[^\"\\\\]|\\\\.)*)\"\\s*;")
        line.findAll(text(files.getValue(pick))).forEach { m ->
            out[unescape(m.groupValues[1])] = unescape(m.groupValues[2])
        }
        return out
    }

    private fun unescape(s: String) = s.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\")

    /** Text in UTF-8 or UTF-16 (pass.strings files are often UTF-16 with a byte-order mark). */
    fun text(b: ByteArray): String = when {
        b.size >= 2 && b[0] == 0xFF.toByte() && b[1] == 0xFE.toByte() -> String(b, 2, b.size - 2, Charsets.UTF_16LE)
        b.size >= 2 && b[0] == 0xFE.toByte() && b[1] == 0xFF.toByte() -> String(b, 2, b.size - 2, Charsets.UTF_16BE)
        b.size >= 3 && b[0] == 0xEF.toByte() && b[1] == 0xBB.toByte() && b[2] == 0xBF.toByte() -> String(b, 3, b.size - 3, Charsets.UTF_8)
        else -> String(b, Charsets.UTF_8)
    }

    /** A wallet item made from a pass (the .pkpass itself is saved alongside by the caller). */
    fun toItem(p: Pass, passFile: String): WalletItem {
        val where = p.allFields.firstOrNull { it.key.contains("venue", true) || it.key.contains("location", true) || it.key.contains("gate", true) }?.value
            ?: p.locations.firstOrNull().orEmpty()
        return WalletItem(
            kind = if (p.isTicket) WalletItem.PASS else WalletItem.CARD,
            name = p.title.ifEmpty { "Pass" },
            number = p.message,
            format = if (p.message.isEmpty()) WalletItem.NO_BARCODE else p.format,
            shown = p.altText,
            colour = p.background ?: WalletItem.DEFAULT_COLOUR,
            whenAt = p.relevant,
            expiry = p.expires,
            where = where.take(120),
            pass = passFile,
            group = if (p.isTicket) "Tickets" else "",
            note = "",
        )
    }

    /** Every pass in a .pkpasses bundle (a zip of .pkpass files), or in a zip of pass folders (PassAndroid). */
    fun splitBundle(bytes: ByteArray): List<ByteArray> {
        val files = unzip(bytes, 200L * 1024 * 1024)
        if ("pass.json" in files) return listOf(bytes)
        val out = ArrayList<ByteArray>()
        files.filterKeys { it.endsWith(".pkpass", true) }.values.forEach { out.add(it) }
        // folders that each hold a pass.json
        files.keys.filter { it.endsWith("/pass.json") }.map { it.removeSuffix("pass.json") }.forEach { dir ->
            out.add(zip(files.filterKeys { it.startsWith(dir) }.mapKeys { it.key.removePrefix(dir) }))
        }
        return out
    }
}
