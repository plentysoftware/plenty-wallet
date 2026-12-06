package org.plentysoftware.wallet

import android.content.Context
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.put
import org.plentysoftware.sync.FileRef
import org.plentysoftware.sync.PlentySyncSource
import java.io.File
import java.io.InputStream

/**
 * Other ways to sync (Settings > Plenty Connect > Other ways to sync): your cards and passes kept in step with your
 * other phone (paired with a QR code, over Wi-Fi) or through a folder, with their photos and pass files.
 *
 * A card is the same record as on Plenty Connect, by the same id on every phone (so a card that also came through the
 * server stays one card). Photos and passes are named by their SHA-256, the way Plenty Connect names files.
 *
 * Left out (never sent, and never deleted on the other phone either):
 *  - ID cards while Keep ID cards on this phone only is on (their photos aren't sent either);
 *  - any card set to "On this phone only";
 *  - cards other people share with you (they come from their owner, through Plenty Connect).
 */
object WalletSyncSource : PlentySyncSource {
    override val collections = listOf(WalletSync.WALLET)

    /** A card names nothing else: its "group" is the group's name, not another record. */
    override val refs: Set<String> = emptySet()

    /** The card's own id, so a card made on the other phone keeps it here too. */
    private const val UID = "uid"
    private const val FRONT = "front"
    private const val BACK = "back"
    private const val PASS = "pass"

    /** A card as the other phone gets it: what Plenty Connect keeps, with each file named by what's in it. */
    fun syncData(store: WalletStore, i: WalletItem): JsonObject = buildJsonObject {
        i.serverData().forEach { (k, v) -> put(k, v) }
        put(FRONT, store.contentHash(i.front) ?: i.frontHash)
        put(BACK, store.contentHash(i.back) ?: i.backHash)
        put(PASS, store.contentHash(i.pass) ?: i.passHash)
        put(UID, i.id)
    }

    override fun records(context: Context, collection: String): Map<String, JsonObject> {
        if (collection != WalletSync.WALLET) return emptyMap()
        val store = WalletStore.get(context)
        return store.all().filter { it.isMine }.associate { it.id to syncData(store, it) }
    }

    /** True when [i] (or a card that looks like [data]) may go to your other phone. */
    fun allowed(context: Context, i: WalletItem?, data: JsonObject?): Boolean {
        val isId = i?.isId ?: ((data?.get("kind") as? JsonPrimitive)?.contentOrNull == WalletItem.ID)
        if (isId && WalletPrefs(context).idsPhoneOnly) return false
        if (i != null && (i.local || !i.isMine)) return false
        return true
    }

    override fun include(context: Context, collection: String, localId: String, data: JsonObject): Boolean =
        allowed(context, WalletStore.get(context).allRaw().firstOrNull { it.id == localId }, data)

    /** The same id everywhere: the card's own (which is also its id on Plenty Connect). */
    override fun sharedIdOf(context: Context, collection: String, localId: String, data: JsonObject): String = localId

    override fun write(context: Context, collection: String, localId: String?, data: JsonObject): String? {
        if (collection != WalletSync.WALLET) return null
        val store = WalletStore.get(context)
        val uid = (data[UID] as? JsonPrimitive)?.contentOrNull?.takeIf { it.isNotBlank() && it.length <= 120 && !it.contains('/') }
        val here = (localId ?: uid)?.let { id -> store.allRaw().firstOrNull { it.id == id && !it.deleted } }
        // someone else's card, or one kept on this phone only: never changed from another phone
        if (here != null && (!here.isMine || here.local)) return null
        val id = here?.id ?: uid?.takeIf { u -> store.allRaw().none { it.id == u } } ?: java.util.UUID.randomUUID().toString()
        val incoming = WalletItem.fromJson(data, id)
        // an ID card from the other phone while this phone keeps them here only: it stays on this phone only
        // (WalletStore.put does that once its photos are here)

        /** A file place: the one here when it's the same file, or waiting for the other phone's (by its hash). */
        fun slot(localName: String, localHash: String, wanted: String): Pair<String, String> = when {
            wanted.isEmpty() -> "" to ""
            localName.isNotEmpty() && store.contentHash(localName) == wanted -> localName to localHash
            else -> "" to wanted
        }
        val (front, frontHash) = slot(here?.front.orEmpty(), here?.frontHash.orEmpty(), incoming.frontHash)
        val (back, backHash) = slot(here?.back.orEmpty(), here?.backHash.orEmpty(), incoming.backHash)
        val (pass, passHash) = slot(here?.pass.orEmpty(), here?.passHash.orEmpty(), incoming.passHash)
        val item = incoming.copy(
            front = front, back = back, pass = pass, frontHash = frontHash, backHash = backHash, passHash = passHash,
            owner = "", share = here?.share ?: "private", local = false,
            used = here?.used ?: 0, uses = here?.uses ?: 0, rev = here?.rev ?: 0,
        )
        store.put(item)
        // the files this card had before and doesn't now
        here?.let { h -> listOf(h.front to front, h.back to back, h.pass to pass).forEach { (old, now) -> if (old.isNotEmpty() && old != now) store.dropFile(old) } }
        return id
    }

    override fun delete(context: Context, collection: String, localId: String) {
        val store = WalletStore.get(context)
        val i = store.get(localId) ?: return
        // only your own, the same as deleting it here: into the recycle bin for 30 days
        if (i.isMine && !i.local) store.delete(localId)
    }

    override fun files(context: Context, collection: String, data: JsonObject): List<FileRef> =
        listOf(FRONT to "image/jpeg", BACK to "image/jpeg", PASS to "application/vnd.apple.pkpass").mapNotNull { (k, type) ->
            (data[k] as? JsonPrimitive)?.contentOrNull?.takeIf { FileRef.HASH.matches(it) }?.let { FileRef(it, -1, type) }
        }

    override fun openFile(context: Context, collection: String, ref: FileRef): InputStream? {
        val store = WalletStore.get(context)
        for (i in store.all()) {
            // only the files of cards that may go to the other phone
            if (!allowed(context, i, null)) continue
            for (name in listOf(i.front, i.back, i.pass)) {
                if (name.isNotEmpty() && store.contentHash(name) == ref.hash) return store.file(name)?.inputStream()
            }
        }
        return null
    }

    override fun saveFile(context: Context, collection: String, ref: FileRef, file: File): Boolean {
        // photos and passes are small (a pass is read whole when it's shown anyway)
        if (file.length() > MAX_FILE) return false
        return WalletStore.get(context).syncedFile(ref.hash, file.readBytes())
    }

    override fun synced(context: Context, changed: Int) {
        WalletWidget.refresh(context)
        Shortcuts.update(context)
    }

    /** A card's photo or pass is never this big (a pass is read in at up to 20 MB). */
    private const val MAX_FILE = 30L * 1024 * 1024
}
