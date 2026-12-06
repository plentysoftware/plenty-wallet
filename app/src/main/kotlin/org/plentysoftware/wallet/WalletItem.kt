package org.plentysoftware.wallet

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import java.util.UUID

/**
 * One thing in your wallet: a loyalty or membership card, a pass or ticket (often from a .pkpass file), or an ID
 * card (a licence, a Medicare card). The pictures and the .pkpass live as files next to the list; here they're
 * named by their file in the app's storage ([front], [back], [pass]) and by their hash on Plenty Connect
 * ([frontHash], [backHash], [passHash]).
 */
data class WalletItem(
    val id: String = UUID.randomUUID().toString(),
    val kind: String = CARD,
    val name: String,
    /** What the barcode holds (the card number for most cards). */
    val number: String = "",
    /** A ZXing barcode format name ("QR_CODE", "EAN_13"...), or [NO_BARCODE] for a card that's just a number. */
    val format: String = NO_BARCODE,
    /** The words shown under the barcode, when they're not [number] (a pass's altText, a card's printed number). */
    val shown: String = "",
    /** The card's colour, 0xAARRGGBB. */
    val colour: Int = DEFAULT_COLOUR,
    val group: String = "",
    val note: String = "",
    /** A balance as written ("1240", "25.50"), and what it's in ("points" or a currency code like "AUD"). */
    val balance: String = "",
    val unit: String = "",
    val from: Long? = null,
    val expiry: Long? = null,
    val starred: Boolean = false,
    val archived: Boolean = false,
    val front: String = "",
    val back: String = "",
    val pass: String = "",
    val frontHash: String = "",
    val backHash: String = "",
    val passHash: String = "",
    /** A pass's date (a flight's departure, a game's start) and where. */
    val whenAt: Long? = null,
    val where: String = "",
    val made: Long = System.currentTimeMillis(),
    val used: Long = 0,
    val uses: Int = 0,
    /** Who it's shared with on Plenty Connect ("private", "household:view", "people:<id>=edit"...); never an ID card. */
    val share: String = "private",
    /** Kept on this phone only: never sent to Plenty Connect. */
    val local: Boolean = false,
    /** Who it belongs to on Plenty Connect: "" for you, or another person's id (a card they shared). */
    val owner: String = "",
    val rev: Long = 0,
    val dirty: Boolean = true,
    val deleted: Boolean = false,
) {
    val isId get() = kind == ID
    val isPass get() = kind == PASS
    val isMine get() = owner.isEmpty()
    val shared get() = share.startsWith("household") || share.startsWith("people:")
    val hasBarcode get() = format != NO_BARCODE && number.isNotEmpty()
    /** What's printed under the barcode. */
    val caption get() = shown.ifEmpty { number }
    /** A card that holds money (a gift card): its balance is in a currency, like "AUD". */
    val isMoney get() = Balance.isCurrency(unit)
    /** The balance as a number, or null when there isn't one (or it isn't a number). */
    val balanceValue get() = Balance.parse(balance)

    /**
     * What Plenty Connect keeps (the files are named by their hashes). A date that's been taken off is sent as null:
     * Plenty Connect 0.20.0 keeps a field a record leaves out (so an older phone can't wipe it), so leaving it out
     * would bring the old date back.
     */
    fun serverData(): JsonObject = buildJsonObject {
        put("kind", kind)
        put("name", name)
        put("number", number)
        put("format", format)
        put("shown", shown)
        put("colour", hex(colour))
        put("group", group)
        put("note", note)
        put("balance", balance)
        put("unit", unit)
        put("from", from)
        put("expiry", expiry)
        put("starred", starred)
        put("archived", archived)
        put("front", frontHash)
        put("back", backHash)
        put("pass", passHash)
        put("when", whenAt)
        put("where", where)
        put("made", made)
    }

    /** Everything, for the list file and backups (the server's shape plus what only this phone knows). */
    fun toJson(withSync: Boolean = true): JsonObject = buildJsonObject {
        put("id", id)
        serverData().forEach { (k, v) -> put(k, v) }
        put("frontFile", front)
        put("backFile", back)
        put("passFile", pass)
        put("used", used)
        put("uses", uses)
        put("share", share)
        put("local", local)
        if (withSync) {
            put("owner", owner)
            put("rev", rev)
            put("dirty", dirty)
            put("deleted", deleted)
        }
    }

    companion object {
        const val CARD = "card"
        const val PASS = "pass"
        const val ID = "id"
        const val NO_BARCODE = "NONE"
        const val DEFAULT_COLOUR = 0xFF5C3A21.toInt()

        /** The colours offered for a card (green, blue, red first, like the icon). */
        val COLOURS = listOf(
            0xFF2F7D4A, 0xFF1F5FAF, 0xFFE2513B, 0xFF7A3E9D, 0xFFF5B841, 0xFF2B6A72,
            0xFFB8432F, 0xFF1E3A5F, 0xFF3A3330, 0xFFC0265E, 0xFF5C3A21, 0xFF6B7F2A,
        ).map { it.toInt() }

        fun hex(c: Int) = "#%06X".format(c and 0xFFFFFF)

        fun parseColour(s: String?): Int? {
            val t = s?.trim()?.removePrefix("#") ?: return null
            return when (t.length) {
                6 -> t.toLongOrNull(16)?.let { (0xFF000000 or it).toInt() }
                8 -> t.toLongOrNull(16)?.toInt()
                else -> null
            }
        }

        private fun JsonObject.str(k: String) = this[k]?.let { (it as? JsonPrimitive)?.contentOrNull } ?: ""
        private fun JsonObject.long(k: String) = (this[k] as? JsonPrimitive)?.let { it.longOrNull ?: it.contentOrNull?.toDoubleOrNull()?.toLong() }
        private fun JsonObject.bool(k: String) = (this[k] as? JsonPrimitive)?.let { it.booleanOrNull ?: (it.contentOrNull == "1") } ?: false

        /** From the list file or a backup ([toJson]), or from the server ([serverData], with [id] given). */
        fun fromJson(o: JsonObject, id: String? = null): WalletItem {
            val kind = o.str("kind").takeIf { it == CARD || it == PASS || it == ID } ?: CARD
            return WalletItem(
                id = id ?: o.str("id").ifEmpty { UUID.randomUUID().toString() },
                kind = kind,
                name = o.str("name").ifEmpty { "Card" },
                number = o.str("number"),
                format = o.str("format").ifEmpty { NO_BARCODE }.let { Barcodes.normalise(it) },
                shown = o.str("shown"),
                colour = parseColour(o.str("colour")) ?: DEFAULT_COLOUR,
                group = o.str("group"),
                note = o.str("note"),
                balance = o.str("balance"),
                unit = o.str("unit"),
                from = o.long("from"),
                expiry = o.long("expiry"),
                starred = o.bool("starred"),
                archived = o.bool("archived"),
                front = o.str("frontFile"),
                back = o.str("backFile"),
                pass = o.str("passFile"),
                frontHash = o.str("front"),
                backHash = o.str("back"),
                passHash = o.str("pass"),
                whenAt = o.long("when"),
                where = o.str("where"),
                made = o.long("made") ?: System.currentTimeMillis(),
                used = o.long("used") ?: 0,
                uses = (o["uses"] as? JsonPrimitive)?.intOrNull ?: 0,
                share = if (kind == ID) "private" else o.str("share").ifEmpty { if (o.bool("shared")) "household" else "private" },
                local = o.bool("local"),
                owner = o.str("owner"),
                rev = o.long("rev") ?: 0,
                dirty = (o["dirty"] as? JsonPrimitive)?.booleanOrNull ?: true,
                deleted = o.bool("deleted"),
            )
        }
    }
}

/**
 * A card's balance, worked out for you: type what's left on the card or what you spent, and the other one follows
 * (like a translator that works both ways). Money keeps its cents; points stay whole.
 */
object Balance {
    fun isCurrency(unit: String) = unit.length == 3 && unit.all { it in 'A'..'Z' }

    /** "1,240", "$25.50", " 25 " → a number; anything else → null. */
    fun parse(text: String): java.math.BigDecimal? {
        val t = text.trim().replace(",", "").replace(" ", "").trimStart('$', '£', '€', '¥')
        if (t.isEmpty() || t.length > 18) return null
        return t.toBigDecimalOrNull()?.takeIf { it.signum() >= 0 }
    }

    /** What's left after spending [spent] of [was]. Never under nothing: you can't spend more than is there. */
    fun leftAfter(was: java.math.BigDecimal, spent: java.math.BigDecimal): java.math.BigDecimal = (was - spent).max(java.math.BigDecimal.ZERO)

    /** What was spent, when [left] is what's on the card now. */
    fun spentFor(was: java.math.BigDecimal, left: java.math.BigDecimal): java.math.BigDecimal = (was - left).max(java.math.BigDecimal.ZERO)

    /** Written back the way it's stored: money with two decimals ("22.50"), points as whole numbers when they are. */
    fun write(value: java.math.BigDecimal, money: Boolean): String =
        if (money) value.setScale(2, java.math.RoundingMode.HALF_UP).toPlainString()
        else value.stripTrailingZeros().let { if (it.scale() < 0) it.setScale(0) else it }.toPlainString()

    /** True when a money card is at or under [low] and still has something on it. */
    fun isLow(item: WalletItem, low: Int): Boolean {
        val v = item.balanceValue ?: return false
        return item.isMoney && v.signum() > 0 && v <= java.math.BigDecimal(low)
    }
}
