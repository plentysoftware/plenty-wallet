package org.plentysoftware.wallet

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectProblem
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.share.PlentyDataSource
import org.plentysoftware.share.PlentyExport
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.fossify.commons.helpers.ensureBackgroundThread
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Your wallet on Plenty Connect. Each card's photos and pass go up as files first, then the card. Cards are yours
 * only unless you share one with the household (never an ID card: the server makes sure of that too). Cards the
 * household shares show here, marked as theirs.
 */
object WalletSync {
    const val WALLET = "wallet"
    private const val EVERY = 60 * 1000L
    private val running = AtomicBoolean(false)

    /** Something changed here: a short sync soon, on Plenty Connect and with your other phone or folder. */
    fun soon(context: Context) {
        try {
            org.plentysoftware.connect.ConnectSync.soon(context)
        } catch (_: Exception) {
        }
        try {
            org.plentysoftware.sync.PlentySync.soon(context)
        } catch (_: Exception) {
        }
    }

    fun maybeSync(context: Context, force: Boolean = false, done: ((String?) -> Unit)? = null) {
        val app = context.applicationContext
        val client = Connect.client(app)
        if (!client.isJoined || (!force && System.currentTimeMillis() - Connect.lastSync(app) < EVERY) || !running.compareAndSet(false, true)) {
            done?.invoke(null)
            return
        }
        ensureBackgroundThread {
            val problem = try {
                val refused = if (Connect.sends(app, WALLET)) syncOnce(app) else null
                Connect.setLastSync(app, System.currentTimeMillis())
                refused
            } catch (e: Exception) {
                e.message ?: e.javaClass.simpleName
            } finally {
                running.set(false)
            }
            Connect.setLastProblem(app, problem)
            done?.invoke(problem)
        }
    }

    private fun mime(what: String) = if (what == "pass") "application/vnd.apple.pkpass" else "image/jpeg"

    /** One sync. Returns a card the server turned down, in plain words (the rest still went), or null. */
    private fun syncOnce(context: Context): String? {
        val client = Connect.client(context)
        val store = WalletStore.get(context)
        // 0. your own cards from an old install or an old phone, taken over (before anything is sent). If it can't be
        // done now (the server is away or updating), the rest of the sync still runs, and it's tried again next time.
        try {
            org.plentysoftware.connect.ConnectRestore.run(context, client, WalletRestore(store, client))
        } catch (_: Exception) {
        }
        // Keep ID cards on this phone only: ID cards whose photos are all here are taken off the server in this sync
        store.sweepIdsPhoneOnly()
        // 1. files first, so each card can name them
        // never for a card kept on this phone only: its pictures stay on the phone
        store.allRaw().filter { it.dirty && !it.deleted && !it.local }.forEach { i ->
            fun up(local: String, hash: String, what: String): String? {
                if (local.isEmpty() || hash.isNotEmpty()) return null
                val f = store.file(local) ?: return null
                val bytes = f.readBytes()
                val answer = client.upload("/api/v1/files", bytes, mime(what)).jsonObject
                return answer["hash"]?.jsonPrimitive?.contentOrNull
            }
            val front = up(i.front, i.frontHash, "front")
            val back = up(i.back, i.backHash, "back")
            val pass = up(i.pass, i.passHash, "pass")
            if (front != null || back != null || pass != null) store.setHashes(i.id, front, back, pass)
        }
        // 2. the cards
        var problem = sendCards(context, client, store)
        // 3. from your other phones and the household
        val me = client.personId
        ConnectPull(context, client, "wallet").pull(listOf(WALLET)) { changes ->
            changes.forEach { ch ->
                val owner = if (me == null || ch.owner == me) "" else ch.owner
                store.fromServer(ch.id, ch.rev, ch.deleted, owner, ch.data, ch.share)
            }
        }
        // 4. the photos and passes the cards here don't have yet (they're small)
        store.all().forEach { i ->
            listOf(Triple("front", i.front, i.frontHash), Triple("back", i.back, i.backHash), Triple("pass", i.pass, i.passHash)).forEach { (what, local, hash) ->
                if (local.isEmpty() && hash.isNotEmpty()) {
                    try {
                        store.gotFile(i.id, what, client.download("/api/v1/files/$hash"))
                    } catch (_: Exception) {
                    }
                }
            }
        }
        // an ID card that came down in this sync, now complete: off the server straight away (not a minute later)
        if (store.sweepIdsPhoneOnly()) problem = sendCards(context, client, store) ?: problem
        return problem
    }

    /**
     * What the server says when it turns a card down (Plenty Connect 0.20.0 and later), in plain words. A reason
     * Wallet doesn't know yet comes in the server's own words when it gave some ([message]).
     */
    fun refusal(context: Context, code: String?, message: String? = null): String? = when (code) {
        null, "" -> null
        "too-big" -> context.getString(R.string.w_sync_too_big)
        "full" -> context.getString(R.string.w_sync_full)
        "private-only" -> context.getString(R.string.w_sync_private_only)
        "taken" -> context.getString(R.string.w_sync_taken)
        "conflict", "not-allowed", "forbidden" -> null
        else -> message?.trim()?.takeIf { it.isNotEmpty() && it.length <= 300 }?.let { context.getString(R.string.w_sync_refused_said, it) }
            ?: context.getString(R.string.w_sync_refused)
    }

    /**
     * The words the Plenty Connect page shows for the cards the server turned down in one sync: the first one's
     * reason with the card's name, and how many more there were.
     */
    fun refusals(context: Context, turnedDown: List<Pair<WalletItem, ConnectProblem>>): String? {
        val said = turnedDown.mapNotNull { (i, p) -> refusal(context, p.code, p.message)?.let { i to it } }
        val (card, why) = said.firstOrNull() ?: return null
        val name = card.name.trim().ifEmpty { WalletStore.kindName(context, card) }
        val first = context.getString(R.string.w_sync_card_said, name, why)
        val more = said.size - 1
        return if (more > 0) first + " " + context.resources.getQuantityString(R.plurals.w_sync_more, more, more) else first
    }

    /**
     * Your changes up to the server. Cards kept on this phone only never go up (one that was up before is taken off).
     * Returns why a card of yours was turned down, if one was (it stays waiting, and is tried again next time).
     */
    private fun sendCards(context: Context, client: org.plentysoftware.connect.ConnectClient, store: WalletStore): String? {
        val turnedDown = ArrayList<Pair<WalletItem, ConnectProblem>>()
        store.allRaw().filter { it.dirty && !(it.local && it.rev == 0L) }.chunked(200).forEach { batch ->
            val body = buildJsonObject {
                put("lastWins", true)
                put("changes", JsonArray(batch.map { i ->
                    buildJsonObject {
                        put("c", WALLET)
                        put("id", i.id)
                        put("base", i.rev)
                        // only the owner says who it's shared with
                        if (i.isMine) put("share", if (i.isId) "private" else i.share)
                        put("deleted", i.deleted || i.local)
                        if (!i.deleted && !i.local) put("data", i.serverData())
                    }
                }))
            }
            val results = client.call("POST", "/api/v1/sync", body).jsonObject["results"]?.jsonArray ?: JsonArray(emptyList())
            results.forEachIndexed { n, e ->
                val o = e.jsonObject
                val i = batch.getOrNull(n) ?: return@forEachIndexed
                if (o["ok"]?.jsonPrimitive?.booleanOrNull == true) store.markSent(i.id, o["rev"]?.jsonPrimitive?.longOrNull ?: i.rev, i)
                else if (!i.isMine) {
                    store.refused(i.id)
                    ConnectPull(context, client, "wallet").reset()
                } else {
                    ConnectProblem.of(o, i.id, WALLET, "")?.let { turnedDown.add(i to it) }
                }
            }
        }
        return refusals(context, turnedDown)
    }

    fun forget(context: Context) {
        WalletStore.get(context).forgetServer()
        ConnectPull(context, Connect.client(context), "wallet").reset()
    }
}

/**
 * Your own cards coming back (Plenty Connect 0.11, ConnectRestore). Wallet names a card on the server by the card's
 * own id (usually a random one, so nothing clashes), but a card an old install or an old phone sent may be named
 * "<that phone's prefix>.<its id>". Those are taken over onto this install's name: a card already here under the old
 * name (pulled before) is renamed, keeping its photos, pass and how often you've used it; a card not here yet is
 * made from the server's copy (its photos and pass come down later in the same sync). Nothing is ever deleted or
 * made twice: a card that looks the same as one already here (same kind, name and number) is left as it is.
 */
class WalletRestore(private val store: WalletStore, private val client: org.plentysoftware.connect.ConnectClient) : org.plentysoftware.connect.ConnectRestore.App {
    override val collections = listOf(WalletSync.WALLET)

    /** New record ids that were a card already here, and the id it had (so a refused move can put it back). */
    private val renamed = HashMap<String, String>()

    override fun isHere(change: ConnectPull.Change, localId: String) = store.allRaw().any { it.id == change.id }

    override fun restore(change: ConnectPull.Change): String? {
        val data = change.data ?: return null
        val own = client.prefix ?: return null
        val tail = if (change.id.length > 13 && change.id[12] == '.') change.id.substring(13) else change.id
        // its own name already (a reinstall that was given the old install's device): nothing to move
        if (change.id.startsWith(own)) {
            if (store.allRaw().none { it.id == change.id }) store.restored(change.id, change.rev, change.share, data)
            return tail
        }
        val local = if (store.allRaw().any { it.id == own + tail }) java.util.UUID.randomUUID().toString() else tail
        val newId = own + local
        // pulled before under its old name: the same card, renamed
        if (store.allRaw().any { it.id == change.id }) {
            if (!store.rekey(change.id, newId)) return null
            renamed[newId] = change.id
            return local
        }
        // the same card already here under another name (imported from a backup, say): left alone, never doubled
        val incoming = WalletItem.fromJson(data, change.id)
        if (store.all().any { it.isMine && it.kind == incoming.kind && it.name == incoming.name && it.number == incoming.number }) return null
        store.restored(newId, change.rev, change.share, data)
        return local
    }

    override fun discard(change: ConnectPull.Change, localId: String) {
        val newId = (client.prefix ?: return) + localId
        val old = renamed.remove(newId)
        if (old != null) store.rekey(newId, old) else store.forgetRestored(newId)
    }
}

/** Move your data and Export everything: the whole wallet as Plenty Wallet's own backup. */
object WalletData : PlentyDataSource {
    override val appName = "Plenty Wallet"
    override val kind = "wallet"

    fun outgoing(context: Context, items: List<WalletItem>): List<Outgoing> {
        val store = WalletStore.get(context)
        return items.map { i ->
            Outgoing(i, store.file(i.front)?.readBytes(), store.file(i.back)?.readBytes(), store.file(i.pass)?.readBytes())
        }
    }

    /** Export a selection: just these cards (by id) go in the next export, then everything again. */
    @Volatile
    var only: Set<String>? = null

    /**
     * The cards an export takes: all of yours, or just [pick]. With Keep ID cards on this phone only, an ID card goes
     * only when it was ticked by hand (it's in [pick]): never in Export everything or Move to a new phone.
     */
    fun exported(context: Context, pick: Set<String>?): List<WalletItem> {
        val idsStay = WalletPrefs(context).idsPhoneOnly
        return WalletStore.get(context).all().filter { it.isMine && (pick == null || it.id in pick) && !(it.isId && idsStay && pick == null) }
    }

    override fun export(context: Context): PlentyExport {
        val mine = exported(context, only)
        return PlentyExport("plenty-wallet-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".zip", "application/zip",
            WalletBackup.write(outgoing(context, mine)))
    }

    override fun partLine(context: Context, part: String): String? {
        val n = exported(context, null).size
        return context.resources.getQuantityString(R.plurals.w_n_cards, n, n)
    }

    /** Choose what to export opens Wallet's own picker (the file type, each card, settings, Plenty Connect details). */
    override fun pickExport(activity: android.app.Activity): Boolean {
        activity.startActivity(android.content.Intent(activity, ExportPickActivity::class.java))
        return true
    }

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val added = WalletImport.read(context, bytes, name, null, null).let { WalletStore.get(context).addAll(it) }
        WalletSync.maybeSync(context, force = true)
        return context.resources.getQuantityString(R.plurals.w_imported, added, added)
    }

    /** What starts a card sent with Send once (the rest is the card as Plenty Wallet's own file, in base64). */
    const val SEND_PREFIX = "PLENTYWALLET1:"

    /**
     * A card for Send once: the card, its photos and pass, as Plenty Wallet's own file inside the QR code (or over
     * Wi-Fi, when it's too big for one). Never an ID card. Who it's shared with on your server doesn't go.
     */
    fun sendText(context: Context, i: WalletItem): String {
        require(!i.isId)
        val clean = i.copy(share = "private", local = false, used = 0, uses = 0)
        val zip = WalletBackup.write(outgoing(context, listOf(clean)))
        return SEND_PREFIX + android.util.Base64.encodeToString(zip, android.util.Base64.NO_WRAP)
    }

    /** The words "Send another way" shares: the card's name and number (never an ID card's). */
    fun plainText(i: WalletItem): String = listOf(i.name, i.caption.takeIf { !i.isId }).filterNotNull().filter { it.isNotEmpty() }.joinToString("\n")

    /** A card sent with Send once from another phone (scanned on Move to a new phone > Receive). ID cards are refused. */
    override fun importText(context: Context, text: String): String? {
        val t = text.trim()
        if (!t.startsWith(SEND_PREFIX)) {
            // a plain card number someone sent: a new card with it, to name and save
            return null
        }
        val bytes = try {
            android.util.Base64.decode(t.removePrefix(SEND_PREFIX), android.util.Base64.NO_WRAP)
        } catch (_: Exception) {
            return null
        }
        if (bytes.size > org.plentysoftware.share.PlentyFiles.MAX_BYTES) return null
        val incoming = WalletImport.read(context, bytes, "card.zip", "application/zip", null).filter { !it.item.isId }
            .map { Incoming(it.item.copy(share = "private", local = false, owner = ""), it.front, it.back, it.pass) }
        val added = WalletStore.get(context).addAll(incoming)
        WalletSync.soon(context)
        return context.resources.getQuantityString(R.plurals.w_imported, added, added)
    }
}

class WalletApp : org.fossify.commons.FossifyApp() {
    override fun onCreate() {
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = WalletData
        // scheduled backups (Settings › Backups): the same export as Your data's
        org.plentysoftware.share.PlentyBackups.schedule(this)
        // Wallet's own settings go in settings files, Move to a new phone and Choose what to export (every one, with its
        // default), Reset puts them back, and a file can only turn the ID card settings on
        WalletPrefs.register()
        // what Wallet asks Android for, in its own words (Settings > Permissions)
        org.plentysoftware.settings.PlentyPermissions.why = mapOf(
            org.plentysoftware.settings.PlentyPermissions.CAMERA to getString(R.string.w_perm_camera_why),
            org.plentysoftware.settings.PlentyPermissions.NOTIFICATIONS to getString(R.string.w_perm_notifications_why),
        )
        // the widget, the Quick Settings tile and the shortcuts, under Make it yours
        org.plentysoftware.settings.SharedPages.makeItYoursExtras = { c -> WalletWidgets.sections(c) }
        org.plentysoftware.bin.PlentyBin.restorers[WalletStore.BIN] = { c, e -> WalletStore.get(c).restoreFromBin(e.data) }
        ensureBackgroundThread { WalletStore.get(this).tidyBin() }
        org.plentysoftware.connect.ConnectSync.register(this) { c, force, done -> WalletSync.maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> WalletSync.forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(WalletSync.WALLET to getString(R.string.w_sync_kind))
        // Other ways to sync: your other phone (QR-paired, over Wi-Fi) and a folder, cards and passes with their files
        org.plentysoftware.sync.PlentySync.register(this, WalletSyncSource)
        WalletWork.schedule(this)
        // a pass added, changed or moved: its on-the-day reminder is set for the right time
        WalletStore.get(this).onChange { ensureBackgroundThread { PassAlarms.schedule(this) } }
        ensureBackgroundThread { PassAlarms.schedule(this) }
        // pass reminder settings that came from a settings file, Move to a new phone or your other phone: the
        // reminders move to match straight away (Settings sets them itself)
        getSharedPreferences(WalletPrefs.FILE, MODE_PRIVATE).registerOnSharedPreferenceChangeListener(remindersFollow)
    }

    /** Kept here: Android only holds on to a settings listener loosely. */
    private val remindersFollow = android.content.SharedPreferences.OnSharedPreferenceChangeListener { _, key ->
        if (key in WalletPrefs.PASS_REMINDER_KEYS) ensureBackgroundThread { PassAlarms.schedule(this) }
    }
}
