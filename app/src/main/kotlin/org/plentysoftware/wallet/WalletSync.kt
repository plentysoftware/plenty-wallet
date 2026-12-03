package org.plentysoftware.wallet

import android.content.Context
import org.plentysoftware.connect.Connect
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

    fun maybeSync(context: Context, force: Boolean = false, done: ((String?) -> Unit)? = null) {
        val app = context.applicationContext
        val client = Connect.client(app)
        if (!client.isJoined || (!force && System.currentTimeMillis() - Connect.lastSync(app) < EVERY) || !running.compareAndSet(false, true)) {
            done?.invoke(null)
            return
        }
        ensureBackgroundThread {
            val problem = try {
                if (Connect.sends(app, WALLET)) syncOnce(app)
                Connect.setLastSync(app, System.currentTimeMillis())
                null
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

    private fun syncOnce(context: Context) {
        val client = Connect.client(context)
        val store = WalletStore.get(context)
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
        // cards kept on this phone only never go up (one that was up before is taken off the server)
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
                }
            }
        }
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
    }

    fun forget(context: Context) {
        WalletStore.get(context).forgetServer()
        ConnectPull(context, Connect.client(context), "wallet").reset()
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

    override fun export(context: Context): PlentyExport {
        val mine = WalletStore.get(context).all().filter { it.isMine }
        return PlentyExport("plenty-wallet-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".zip", "application/zip",
            WalletBackup.write(outgoing(context, mine)))
    }

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val added = WalletImport.read(context, bytes, name, null, null).let { WalletStore.get(context).addAll(it) }
        WalletSync.maybeSync(context, force = true)
        return context.resources.getQuantityString(R.plurals.w_imported, added, added)
    }
}

class WalletApp : org.fossify.commons.FossifyApp() {
    override fun onCreate() {
        super.onCreate()
        org.plentysoftware.share.PlentyData.app = WalletData
        org.plentysoftware.bin.PlentyBin.restorers[WalletStore.BIN] = { c, e -> WalletStore.get(c).restoreFromBin(e.data) }
        ensureBackgroundThread { WalletStore.get(this).tidyBin() }
        org.plentysoftware.connect.ConnectSync.register(this) { c, force, done -> WalletSync.maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> WalletSync.forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(WalletSync.WALLET to getString(R.string.w_sync_kind))
        WalletWork.schedule(this)
    }
}
