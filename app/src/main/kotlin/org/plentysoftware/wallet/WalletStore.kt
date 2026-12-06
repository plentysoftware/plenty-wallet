package org.plentysoftware.wallet

import android.content.Context
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.security.MessageDigest

/**
 * Your wallet on this phone: the list (wallet.json) and each card's photos and pass (in files/). Every change marks
 * the card for Plenty Connect; deleting puts it in the recycle bin for 30 days, files and all.
 */
class WalletStore private constructor(context: Context) {
    private val app = context.applicationContext
    val dir = File(app.filesDir, "wallet-files").apply { mkdirs() }
    val binDir = File(app.filesDir, "wallet-bin").apply { mkdirs() }
    private val listFile = File(app.filesDir, "wallet.json")
    private val items = LinkedHashMap<String, WalletItem>()
    private val listeners = ArrayList<() -> Unit>()
    private val json = Json { ignoreUnknownKeys = true }

    init {
        load()
    }

    /** Everything you can see, most used first (starred above the rest). */
    fun all(): List<WalletItem> = synchronized(this) { items.values.filterNot { it.deleted } }
        .sortedWith(compareByDescending<WalletItem> { it.starred }.thenByDescending { it.uses }.thenByDescending { it.used }.thenBy { it.name.lowercase() })

    fun allRaw(): List<WalletItem> = synchronized(this) { items.values.toList() }
    fun get(id: String) = synchronized(this) { items[id] }?.takeIf { !it.deleted }
    fun file(name: String): File? = name.takeIf { it.isNotEmpty() && !it.contains('/') }?.let { File(dir, it) }?.takeIf { it.exists() }

    /** The groups in use, in the order you made them (the shared defaults first if nothing's set). */
    fun groups(): List<String> {
        val prefs = WalletPrefs(app)
        val used = all().map { it.group }.filter { it.isNotEmpty() }
        return (prefs.groups + used).distinct()
    }

    fun put(given: WalletItem, notify: Boolean = true) {
        // Keep ID cards on this phone only: every ID card of yours is kept on this phone only, new ones included (one
        // still waiting for its photos from the server waits for them first, so they aren't lost)
        val prefs = WalletPrefs(app)
        val forced = prefs.idsPhoneOnly && given.isId && given.isMine && !given.local && allFilesHere(given)
        if (forced) prefs.idsMadeLocal = prefs.idsMadeLocal + given.id
        val item = if (forced) given.copy(local = true) else given
        // kept on this phone only: the server's copies of its pictures go after a while, so they're sent again if it's
        // shared later
        val kept = if (item.local) item.copy(frontHash = "", backHash = "", passHash = "") else item
        synchronized(this) { items[item.id] = kept.copy(dirty = true, deleted = false, share = if (item.isId) "private" else item.share) }
        save(notify)
    }

    /** You opened it: it moves up the list. */
    fun used(id: String) {
        synchronized(this) { items[id]?.let { items[id] = it.copy(used = System.currentTimeMillis(), uses = it.uses + 1) } }
        save(notify = false)
    }

    /** Saves a picture or pass for [id] and returns its file name. */
    fun saveFile(id: String, what: String, bytes: ByteArray): String {
        val name = "$id-$what-${System.currentTimeMillis().toString(36)}"
        File(dir, name).writeBytes(bytes)
        return name
    }

    /** A file nothing points at any more (replaced or removed). */
    fun dropFile(name: String) {
        if (name.isEmpty()) return
        val stillUsed = synchronized(this) { items.values.any { it.front == name || it.back == name || it.pass == name } }
        if (!stillUsed) file(name)?.delete()
    }

    /** Cards from a file (another app's backup, a spreadsheet, a pass): added beside what's here, not over it. */
    fun addAll(incoming: List<Incoming>): Int {
        var n = 0
        for (inc in incoming) {
            val base = inc.item
            // the same card twice (the same backup imported again): skip it
            val same = all().any { it.name == base.name && it.number == base.number && it.kind == base.kind && (base.pass.isEmpty() || it.pass.isNotEmpty()) }
            if (same) continue
            val id = if (get(base.id) == null && synchronized(this) { items[base.id] } == null) base.id else java.util.UUID.randomUUID().toString()
            val item = base.copy(
                id = id,
                front = inc.front?.let { saveFile(id, "front", it) } ?: "",
                back = inc.back?.let { saveFile(id, "back", it) } ?: "",
                pass = inc.pass?.let { saveFile(id, "pass", it) } ?: "",
                frontHash = "", backHash = "", passHash = "", owner = "", rev = 0,
            )
            synchronized(this) { items[id] = item.copy(dirty = true, deleted = false) }
            n++
        }
        save()
        return n
    }

    /** Into the recycle bin and off this phone, without telling the server (it's gone there already). */
    private fun toBinOnly(item: WalletItem) {
        try {
            val kept = buildJsonObject {
                item.copy(rev = 0, frontHash = "", backHash = "", passHash = "").toJson(withSync = false).forEach { (k, v) -> put(k, v) }
                listOf("frontFile" to item.front, "backFile" to item.back, "passFile" to item.pass).forEach { (k, f) ->
                    val from = file(f)
                    if (from != null) {
                        val to = File(binDir, f)
                        if (!from.renameTo(to)) from.copyTo(to, overwrite = true)
                        put(k, f)
                    } else put(k, "")
                }
            }
            org.plentysoftware.bin.PlentyBin.put(app, BIN, item.name, kindName(app, item), kept.toString())
        } catch (_: Exception) {
        }
        synchronized(this) { items.remove(item.id) }
        save()
    }

    /** Deleting: into the recycle bin for 30 days, with its files. */
    fun delete(id: String) {
        val item = synchronized(this) { items[id] }?.takeIf { !it.deleted } ?: return
        try {
            val kept = buildJsonObject {
                item.toJson(withSync = false).forEach { (k, v) -> put(k, v) }
                listOf("frontFile" to item.front, "backFile" to item.back, "passFile" to item.pass).forEach { (k, f) ->
                    val from = file(f)
                    if (from != null) {
                        val to = File(binDir, f)
                        if (!from.renameTo(to)) from.copyTo(to, overwrite = true)
                        put(k, f)
                    } else put(k, "")
                }
            }
            org.plentysoftware.bin.PlentyBin.put(app, BIN, item.name, kindName(app, item), kept.toString())
        } catch (_: Exception) {
        }
        synchronized(this) {
            if (item.rev == 0L || !item.isMine) {
                items.remove(id)
            } else {
                items[id] = item.copy(dirty = true, deleted = true, front = "", back = "", pass = "")
            }
        }
        save()
    }

    fun restoreFromBin(data: String): Boolean {
        val o = json.parseToJsonElement(data) as? JsonObject ?: return false
        val item = WalletItem.fromJson(o)
        listOf(item.front, item.back, item.pass).filter { it.isNotEmpty() }.forEach { f ->
            val b = File(binDir, f)
            if (b.exists() && !b.renameTo(File(dir, f))) b.copyTo(File(dir, f), overwrite = true).also { b.delete() }
        }
        put(item.copy(rev = 0, owner = "", frontHash = "", backHash = "", passHash = ""))
        return true
    }

    fun tidyBin() {
        val wanted = org.plentysoftware.bin.PlentyBin.all(app).filter { it.kind == BIN }.flatMap {
            try {
                val o = json.parseToJsonElement(it.data) as JsonObject
                listOf("frontFile", "backFile", "passFile").mapNotNull { k -> (o[k] as? kotlinx.serialization.json.JsonPrimitive)?.content }
            } catch (_: Exception) {
                emptyList()
            }
        }.toSet()
        binDir.listFiles()?.filter { it.name !in wanted }?.forEach { it.delete() }
        // and any file no card uses
        val used = allRaw().flatMap { listOf(it.front, it.back, it.pass) }.toSet()
        dir.listFiles()?.filter { it.name !in used && System.currentTimeMillis() - it.lastModified() > 60 * 60 * 1000 }?.forEach { it.delete() }
    }

    // ---------------------------------------------------------------- Plenty Connect

    fun setHashes(id: String, front: String?, back: String?, pass: String?) {
        synchronized(this) {
            items[id]?.let { items[id] = it.copy(frontHash = front ?: it.frontHash, backHash = back ?: it.backHash, passHash = pass ?: it.passHash) }
        }
        save(notify = false)
    }

    fun markSent(id: String, rev: Long, sentWhile: WalletItem) {
        synchronized(this) {
            val now = items[id] ?: return
            when {
                now.deleted -> items.remove(id)
                // changed again while it was on its way: send again next time
                now.copy(rev = 0, dirty = true) != sentWhile.copy(rev = 0, dirty = true) -> items[id] = now.copy(rev = rev)
                else -> items[id] = now.copy(rev = rev, dirty = false)
            }
        }
        save(notify = false)
    }

    /** A card from your other phones or the household, or a change to one. Its files come down separately. */
    fun fromServer(id: String, rev: Long, deleted: Boolean, owner: String, data: JsonObject?, share: String = "private") {
        // an ID card of yours taken off the server by another phone (deleted there, or kept on that phone only): this
        // phone's copy goes to the recycle bin for 30 days, photos and all, rather than straight away
        val idHere = synchronized(this) { items[id] }?.takeIf { it.isId && it.isMine && !it.local && !it.dirty && !it.deleted }
        if ((deleted || data == null) && idHere != null) {
            toBinOnly(idHere)
            return
        }
        synchronized(this) {
            val here = items[id]
            if (here != null && here.local) return@synchronized // on this phone only: the server's copy (or its going) doesn't touch it
            if (deleted || data == null) {
                if (here != null) listOf(here.front, here.back, here.pass).forEach { f -> file(f)?.delete() }
                items.remove(id)
                return@synchronized
            }
            if (here != null && here.dirty && !here.deleted) {
                items[id] = here.copy(rev = maxOf(rev, here.rev))
                return@synchronized
            }
            val incoming = WalletItem.fromJson(data, id)
            // keep the files already here when the server's are the same ones
            fun keep(local: String, localHash: String, hash: String) = if (local.isNotEmpty() && localHash == hash && hash.isNotEmpty()) local else ""
            val front = here?.let { keep(it.front, it.frontHash, incoming.frontHash) } ?: ""
            val back = here?.let { keep(it.back, it.backHash, incoming.backHash) } ?: ""
            val pass = here?.let { keep(it.pass, it.passHash, incoming.passHash) } ?: ""
            here?.let { h -> listOf(h.front to front, h.back to back, h.pass to pass).forEach { (old, kept) -> if (old.isNotEmpty() && old != kept) file(old)?.delete() } }
            items[id] = incoming.copy(
                front = front, back = back, pass = pass, owner = owner,
                share = share, local = false,
                used = here?.used ?: 0, uses = here?.uses ?: 0, rev = rev, dirty = false,
            )
        }
        save()
    }

    /**
     * A card of yours taken back from an old install or phone (WalletRestore): made from the server's copy under
     * [id], its photos and pass to come down in the sync. Never over a card already here.
     */
    fun restored(id: String, rev: Long, share: String, data: JsonObject) {
        synchronized(this) {
            if (items.containsKey(id)) return
            val i = WalletItem.fromJson(data, id)
            items[id] = i.copy(front = "", back = "", pass = "", owner = "", share = if (i.isId) "private" else share, local = false, rev = rev, dirty = false, deleted = false)
        }
        save()
    }

    /** A card renamed on the server (taken over by this install): the same card, photos, pass and uses kept. */
    fun rekey(from: String, to: String): Boolean {
        synchronized(this) {
            if (!items.containsKey(from) || items.containsKey(to)) return false
            val copy = LinkedHashMap<String, WalletItem>()
            items.forEach { (k, v) -> if (k == from) copy[to] = v.copy(id = to) else copy[k] = v }
            items.clear()
            items.putAll(copy)
        }
        save()
        return true
    }

    /** A card [restored] made, taken off again (the server said no to the move): only if nothing's changed it since. */
    fun forgetRestored(id: String) {
        synchronized(this) {
            val i = items[id] ?: return
            if (i.dirty || !i.isMine) return
            listOf(i.front, i.back, i.pass).forEach { f -> file(f)?.delete() }
            items.remove(id)
        }
        save()
    }

    /** A file fetched from the server, for [id]'s [what] ("front", "back" or "pass"). */
    fun gotFile(id: String, what: String, bytes: ByteArray) {
        val name = saveFile(id, what, bytes)
        synchronized(this) {
            val i = items[id] ?: return@synchronized
            items[id] = when (what) {
                "front" -> i.copy(front = name)
                "back" -> i.copy(back = name)
                else -> i.copy(pass = name)
            }
        }
        save()
    }

    /**
     * A photo or pass that came from your other phone (or a sync folder), for every card of yours still waiting for
     * the file with this [hash] in that place. Its hash is cleared so Plenty Connect gets a copy too at the next sync.
     * True if a card took it.
     */
    fun syncedFile(hash: String, bytes: ByteArray): Boolean {
        val waiting = synchronized(this) {
            items.values.filter { !it.deleted }.flatMap { i ->
                listOfNotNull(
                    "front".takeIf { i.front.isEmpty() && i.frontHash == hash },
                    "back".takeIf { i.back.isEmpty() && i.backHash == hash },
                    "pass".takeIf { i.pass.isEmpty() && i.passHash == hash },
                ).map { i.id to it }
            }
        }
        if (waiting.isEmpty()) return false
        waiting.forEach { (id, what) ->
            val name = saveFile(id, what, bytes)
            synchronized(this) {
                val i = items[id] ?: return@synchronized
                items[id] = when (what) {
                    "front" -> i.copy(front = name, frontHash = "", dirty = true)
                    "back" -> i.copy(back = name, backHash = "", dirty = true)
                    else -> i.copy(pass = name, passHash = "", dirty = true)
                }
            }
        }
        save()
        return true
    }

    /** The SHA-256 of a file of a card (base64url, the name Plenty Connect gives a file), worked out once per file. */
    fun contentHash(name: String): String? {
        if (name.isEmpty()) return null
        hashes[name]?.let { return it }
        val f = file(name) ?: return null
        return try {
            org.plentysoftware.sync.FileRef.hashOf(f).also { hashes[name] = it }
        } catch (_: Exception) {
            null
        }
    }

    /** File names never change what's in them (a new photo or pass gets a new name), so a file's hash can be kept. */
    private val hashes = java.util.concurrent.ConcurrentHashMap<String, String>()

    /**
     * Keep ID cards on this phone only, turned on or off. On: every ID card of yours becomes "on this phone only", so
     * the next sync takes its copy (and its photos) off the server and nothing about it is sent again. Off: the ones
     * the setting made phone-only go back to your account (sent again, photos and all); one you'd set to this phone
     * only yourself stays that way.
     */
    fun applyIdsPhoneOnly(on: Boolean) {
        val prefs = WalletPrefs(app)
        prefs.idsPhoneOnly = on
        if (on) {
            idsStillOnServer().forEach { put(it) }
        } else {
            val made = prefs.idsMadeLocal
            prefs.idsMadeLocal = emptySet()
            allRaw().filter { it.id in made && it.local && !it.deleted }.forEach { put(it.copy(local = false)) }
        }
    }

    /**
     * With Keep ID cards on this phone only on: an ID card of yours that came from the server (from your other phone,
     * or back after a reinstall) is made phone-only too, once its photos and pass are all here (so nothing is lost),
     * and its copy on the server is taken off. True if any changed.
     */
    fun sweepIdsPhoneOnly(): Boolean {
        if (!WalletPrefs(app).idsPhoneOnly) return false
        val ready = idsStillOnServer().filter { allFilesHere(it) }
        ready.forEach { put(it) }
        return ready.isNotEmpty()
    }

    /** Every photo and pass the card names on the server is on the phone too. */
    private fun allFilesHere(i: WalletItem) =
        listOf(i.front to i.frontHash, i.back to i.backHash, i.pass to i.passHash).all { (local, hash) -> hash.isEmpty() || local.isNotEmpty() }

    private fun idsStillOnServer() = allRaw().filter { it.isId && it.isMine && !it.local && !it.deleted }

    /** Where a card of yours is kept, and who it's shared with (an ID card: never shared). */
    fun setPlace(id: String, share: String, local: Boolean) {
        val i = get(id) ?: return
        put(i.copy(share = if (i.isId || local) "private" else share, local = local))
    }

    /** A change to someone else's card was turned down (you can only view it): the server's copy comes back. */
    fun refused(id: String) {
        synchronized(this) {
            val i = items[id] ?: return@synchronized
            items[id] = i.copy(dirty = false)
        }
        save(notify = false)
    }

    fun forgetServer() {
        synchronized(this) {
            items.entries.removeAll { it.value.deleted || !it.value.isMine }
            items.replaceAll { _, v -> v.copy(rev = 0, dirty = true, frontHash = "", backHash = "", passHash = "") }
        }
        save()
    }

    fun onChange(l: () -> Unit) = synchronized(listeners) { listeners.add(l) }
    fun removeListener(l: () -> Unit) = synchronized(listeners) { listeners.remove(l) }

    // ---------------------------------------------------------------- the list file

    private fun load() {
        try {
            if (!listFile.exists()) return
            val a = json.parseToJsonElement(listFile.readText()) as JsonArray
            a.forEach { e -> (e as? JsonObject)?.let { WalletItem.fromJson(it) }?.let { items[it.id] = it } }
        } catch (_: Exception) {
        }
    }

    private fun save(notify: Boolean = true) {
        try {
            val list = buildJsonArray { synchronized(this@WalletStore) { items.values.toList() }.forEach { add(it.toJson()) } }
            val tmp = File(listFile.parentFile, "wallet.json.tmp")
            tmp.writeText(list.toString())
            tmp.renameTo(listFile)
        } catch (_: Exception) {
        }
        if (notify) synchronized(listeners) { listeners.toList() }.forEach { it() }
        WalletWidget.refresh(app)
    }

    companion object {
        const val BIN = "wallet"
        @Volatile private var instance: WalletStore? = null
        fun get(context: Context) = instance ?: synchronized(this) { instance ?: WalletStore(context).also { instance = it } }

        fun sha256(b: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }

        fun kindName(context: Context, i: WalletItem) = context.getString(when (i.kind) {
            WalletItem.PASS -> R.string.w_kind_pass
            WalletItem.ID -> R.string.w_kind_id
            else -> R.string.w_kind_card
        })
    }
}

/** Plenty Wallet's own settings. */
class WalletPrefs(context: Context) {
    private val p = context.getSharedPreferences(FILE, Context.MODE_PRIVATE)

    companion object {
        /** The settings file (also in settings files and Move to a new phone: see [register]). */
        const val FILE = "plenty_wallet"

        const val LOCK_IDS = "lock_ids"
        const val IDS_PHONE_ONLY = "ids_phone_only"

        /** Choices a text setting may have (anything else in a file is left out). */
        val SORTS = setOf("used", "name", "added")
        val LOOKS = setOf("stack", "list")
        val PASS_UPDATES = setOf("off", "wifi", "any")

        /**
         * Every setting you can change, with its default (the same as the getters below), so Move to a new phone, a
         * settings file and phone sync give a new phone all of them, not only the ones it has set already.
         */
        val DEFAULTS: Map<String, Any> = mapOf(
            "brightness" to true,
            "screen_on" to true,
            IDS_PHONE_ONLY to false,
            LOCK_IDS to true,
            "sort" to "used",
            "look" to "stack",
            "groups" to "Shopping\nTickets\nID\nFuel",
            "pass_reminders" to true,
            "expiry_days" to 14,
            "pass_updates" to "any",
            "flight_lead" to 180,
            "event_lead" to 120,
            "gift_reminders" to false,
            "gift_low" to 10,
        )

        /** The settings the on-the-day pass reminders are set from. */
        val PASS_REMINDER_KEYS = setOf("pass_reminders", "flight_lead", "event_lead")

        /**
         * This phone's own: the group the main screen is showing now, which ID cards this phone made phone-only (the
         * cards are this phone's to put back), and which reminders this phone has already shown.
         */
        val THIS_PHONE_ONLY = arrayOf("filter", "ids_made_local", "reminded_*")

        /**
         * Wallet's settings file in settings files, Move to a new phone, Choose what to export and phone sync, with
         * every setting's default. Lock ID cards and Keep ID cards on this phone only keep you safe, so a file can
         * only turn them on, never off (turning the lock off asks for your fingerprint, face or PIN). Called when the
         * app starts.
         */
        fun register() {
            val f = org.plentysoftware.settings.PlentySettingsFile
            f.addFile(FILE, defaults = DEFAULTS)
            f.protect(FILE, LOCK_IDS, safeValue = true)
            f.protect(FILE, IDS_PHONE_ONLY, safeValue = true)
            f.phoneOnly(FILE, *THIS_PHONE_ONLY)
            val rules = org.plentysoftware.settings.PlentySettingsRules
            rules.appTextRules = rules.appTextRules + mapOf(
                "sort" to { v: String -> v in SORTS },
                "look" to { v: String -> v in LOOKS },
                "pass_updates" to { v: String -> v in PASS_UPDATES },
                "groups" to { v: String -> v.length <= 4000 && v.split('\n').all { it.length <= 100 } },
            )
        }
    }

    var brightness: Boolean
        get() = p.getBoolean("brightness", true)
        set(v) = p.edit().putBoolean("brightness", v).apply()

    var keepScreenOn: Boolean
        get() = p.getBoolean("screen_on", true)
        set(v) = p.edit().putBoolean("screen_on", v).apply()

    /** Keep ID cards on this phone only: never sent to Plenty Connect, and taken off it. Off by default. */
    var idsPhoneOnly: Boolean
        get() = p.getBoolean("ids_phone_only", false)
        set(v) = p.edit().putBoolean("ids_phone_only", v).apply()

    /** The ID cards that setting made phone-only (put back on your account when it's turned off). */
    var idsMadeLocal: Set<String>
        get() = p.getStringSet("ids_made_local", emptySet())?.toSet() ?: emptySet()
        set(v) = p.edit().putStringSet("ids_made_local", v).apply()

    /** ID cards ask for your fingerprint, face or PIN before they show. */
    var lockIds: Boolean
        get() = p.getBoolean("lock_ids", true)
        set(v) = p.edit().putBoolean("lock_ids", v).apply()

    /** "used" (most used first), "name" or "added". */
    var sort: String
        get() = p.getString("sort", "used")?.takeIf { it in SORTS } ?: "used"
        set(v) = p.edit().putString("sort", v).apply()

    /** "stack" (cards overlapping, like a wallet) or "list". */
    var look: String
        get() = p.getString("look", "stack")?.takeIf { it in LOOKS } ?: "stack"
        set(v) = p.edit().putString("look", v).apply()

    var filter: String
        get() = p.getString("filter", "") ?: ""
        set(v) = p.edit().putString("filter", v).apply()

    var groups: List<String>
        get() = p.getString("groups", null)?.split('\n')?.filter { it.isNotBlank() } ?: listOf("Shopping", "Tickets", "ID", "Fuel")
        set(v) = p.edit().putString("groups", v.joinToString("\n")).apply()

    /** A reminder on the day of a pass (a flight, a game). */
    var passReminders: Boolean
        get() = p.getBoolean("pass_reminders", true)
        set(v) = p.edit().putBoolean("pass_reminders", v).apply()

    /** Days before a card or ID runs out to remind you (0: never). */
    var expiryDays: Int
        get() = p.getInt("expiry_days", 14).coerceIn(0, 365)
        set(v) = p.edit().putInt("expiry_days", v).apply()

    /**
     * Fetch updated passes from the airline or venue: "off", "wifi" or "any". Any connection by default: a pass
     * matters most at the airport or the stadium, away from home Wi-Fi.
     */
    var passUpdates: String
        get() = p.getString("pass_updates", "any")?.takeIf { it in PASS_UPDATES } ?: "any"
        set(v) = p.edit().putString("pass_updates", v).apply()

    /** How long before a flight the on-the-day reminder comes, in minutes. */
    var flightLead: Int
        get() = p.getInt("flight_lead", 180).coerceIn(0, 24 * 60)
        set(v) = p.edit().putInt("flight_lead", v).apply()

    /** How long before anything else (a game, a show, a train) the on-the-day reminder comes, in minutes. */
    var eventLead: Int
        get() = p.getInt("event_lead", 120).coerceIn(0, 24 * 60)
        set(v) = p.edit().putInt("event_lead", v).apply()

    /**
     * Gift card reminders: the balance getting low, and money left on a card about to run out. Off by default:
     * the balance is only as right as what you type in.
     */
    var giftReminders: Boolean
        get() = p.getBoolean("gift_reminders", false)
        set(v) = p.edit().putBoolean("gift_reminders", v).apply()

    /** "Low" for a gift card: at or under this much (in the card's own money). */
    var giftLow: Int
        get() = p.getInt("gift_low", 10).coerceIn(0, 100_000)
        set(v) = p.edit().putInt("gift_low", v).apply()

    fun reminded(key: String) = p.getBoolean("reminded_$key", false)
    fun setReminded(key: String) = p.edit().putBoolean("reminded_$key", true).apply()
}
