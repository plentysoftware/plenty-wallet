package org.plentysoftware.wallet

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.plentysoftware.sync.FileRef
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/**
 * 0.20.0: phone-to-phone and folder sync (what goes, what stays, files by their hash), ID cards kept out of exports
 * while they're kept on this phone only, Add to calendar's events, Send once, and dates taken off a card.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class Wallet020Test {
    private lateinit var c: Context
    private lateinit var store: WalletStore
    private lateinit var prefs: WalletPrefs

    @Before
    fun fresh() {
        c = ApplicationProvider.getApplicationContext()
        WalletStore::class.java.getDeclaredField("instance").apply { isAccessible = true }.set(null, null)
        store = WalletStore.get(c)
        prefs = WalletPrefs(c)
        prefs.idsPhoneOnly = false
        prefs.idsMadeLocal = emptySet()
    }

    private fun card(name: String, kind: String = WalletItem.CARD, front: ByteArray? = null, local: Boolean = false): WalletItem {
        val id = java.util.UUID.randomUUID().toString()
        val f = front?.let { store.saveFile(id, "front", it) } ?: ""
        val i = WalletItem(id = id, name = name, kind = kind, number = "1234", front = f, local = local)
        store.put(i)
        return store.get(id)!!
    }

    private fun hashOf(b: ByteArray) = FileRef.hashOf(b.inputStream())

    @Test
    fun aDateTakenOffIsSentAsNull() {
        val d = WalletItem(name = "Gym").serverData()
        assertEquals(JsonNull, d["expiry"])
        assertEquals(JsonNull, d["from"])
        assertEquals(JsonNull, d["when"])
        // and read back as no date
        assertNull(WalletItem.fromJson(d, "x").expiry)
        assertEquals(5L, WalletItem.fromJson(WalletItem(name = "Gym", expiry = 5L).serverData(), "x").expiry)
    }

    @Test
    fun recordsNameFilesByWhatsInThem() {
        val photo = byteArrayOf(1, 2, 3, 4)
        val i = card("Library", front = photo)
        val r = WalletSyncSource.records(c, WalletSync.WALLET)[i.id]!!
        assertEquals(hashOf(photo), (r["front"] as JsonPrimitive).content)
        assertEquals(i.id, (r["uid"] as JsonPrimitive).content)
        assertEquals(listOf(hashOf(photo)), WalletSyncSource.files(c, WalletSync.WALLET, r).map { it.hash })
        // the file is there to send, by its hash
        assertNotNull(WalletSyncSource.openFile(c, WalletSync.WALLET, FileRef(hashOf(photo))))
        assertNull(WalletSyncSource.openFile(c, WalletSync.WALLET, FileRef(hashOf(byteArrayOf(9)))))
        // the same card everywhere: its own id
        assertEquals(i.id, WalletSyncSource.sharedIdOf(c, WalletSync.WALLET, i.id, r))
    }

    @Test
    fun idCardsStayWhileKeptOnThisPhoneOnly() {
        val id = card("Licence", WalletItem.ID, front = byteArrayOf(7, 7))
        val gym = card("Gym")
        val idData = WalletSyncSource.records(c, WalletSync.WALLET)[id.id]!!
        assertTrue(WalletSyncSource.include(c, WalletSync.WALLET, id.id, idData))
        store.applyIdsPhoneOnly(true)
        assertFalse(WalletSyncSource.include(c, WalletSync.WALLET, id.id, idData))
        assertTrue(WalletSyncSource.include(c, WalletSync.WALLET, gym.id, WalletSyncSource.records(c, WalletSync.WALLET)[gym.id]!!))
        // its photo isn't sent either
        assertNull(WalletSyncSource.openFile(c, WalletSync.WALLET, FileRef(hashOf(byteArrayOf(7, 7)))))
        // a card set to this phone only stays too
        val here = card("Locker", local = true)
        assertFalse(WalletSyncSource.include(c, WalletSync.WALLET, here.id, WalletSyncSource.records(c, WalletSync.WALLET)[here.id]!!))
    }

    @Test
    fun aCardFromTheOtherPhoneWaitsForItsFileThenTakesIt() {
        val photo = byteArrayOf(5, 6, 7)
        val data = buildJsonObject {
            WalletItem(name = "Pool", number = "99").serverData().forEach { (k, v) -> put(k, v) }
            put("front", hashOf(photo))
            put("uid", "other-phone-card")
        }
        val id = WalletSyncSource.write(c, WalletSync.WALLET, null, data)
        assertEquals("other-phone-card", id)
        val waiting = store.get(id!!)!!
        assertEquals("", waiting.front)
        assertEquals(hashOf(photo), waiting.frontHash)
        // reading it back isn't a change: the same hash
        assertEquals(hashOf(photo), (WalletSyncSource.records(c, WalletSync.WALLET)[id]!!["front"] as JsonPrimitive).content)
        val f = File(c.cacheDir, "part").apply { writeBytes(photo) }
        assertTrue(WalletSyncSource.saveFile(c, WalletSync.WALLET, FileRef(hashOf(photo)), f))
        val got = store.get(id)!!
        assertTrue(store.file(got.front)!!.readBytes().contentEquals(photo))
        // cleared, so Plenty Connect gets a copy too
        assertEquals("", got.frontHash)
        // an unchanged file stays as it is when the card changes
        val again = WalletSyncSource.write(c, WalletSync.WALLET, id, buildJsonObject {
            data.forEach { (k, v) -> put(k, v) }
            put("name", "Pool (new)")
        })
        assertEquals(id, again)
        assertEquals(got.front, store.get(id)!!.front)
        assertEquals("Pool (new)", store.get(id)!!.name)
    }

    @Test
    fun someoneElsesCardIsNeverChangedFromTheOtherPhone() {
        store.fromServer("theirs", 3, false, "person2", WalletItem(name = "Shared").serverData(), "household:view")
        assertNull(WalletSyncSource.write(c, WalletSync.WALLET, "theirs", WalletItem(name = "Changed").serverData()))
        assertEquals("Shared", store.get("theirs")!!.name)
        // and it isn't sent
        assertFalse(WalletSyncSource.records(c, WalletSync.WALLET).containsKey("theirs"))
    }

    @Test
    fun aDeleteFromTheOtherPhoneGoesToTheBin() {
        val i = card("Old card")
        WalletSyncSource.delete(c, WalletSync.WALLET, i.id)
        assertNull(store.get(i.id))
        assertTrue(org.plentysoftware.bin.PlentyBin.all(c).any { it.kind == WalletStore.BIN && it.title == "Old card" })
    }

    @Test
    fun exportsLeaveIdCardsOutUnlessTicked() {
        val id = card("Licence", WalletItem.ID)
        val gym = card("Gym")
        assertEquals(setOf(id.id, gym.id), WalletData.exported(c, null).map { it.id }.toSet())
        prefs.idsPhoneOnly = true
        assertEquals(setOf(gym.id), WalletData.exported(c, null).map { it.id }.toSet())
        // ticked by hand in Choose what to export: it goes
        assertEquals(setOf(id.id), WalletData.exported(c, setOf(id.id)).map { it.id }.toSet())
        val all = WalletBackup.read(PkPass.unzip(WalletData.export(c).bytes, 10L * 1024 * 1024))
        assertEquals(listOf("Gym"), all.map { it.item.name })
    }

    @Test
    fun calendarEventsFollowTheRules() {
        val pass = WalletItem(name = "Flight to Cairns", kind = WalletItem.PASS, number = "SECRET123", whenAt = 1_000_000L, where = "Gate 4")
        val e = WalletCalendar.event(c, pass, WalletCalendar.What.EVENT)
        assertFalse(e.allDay)
        assertEquals(1_000_000L + 2 * 60 * 60 * 1000L, e.end)
        assertNull(e.reminderMinutes)
        assertEquals("Gate 4", e.location)
        val gift = WalletItem(name = "Gift card", number = "SECRET123", expiry = 5_000_000L)
        val x = WalletCalendar.event(c, gift, WalletCalendar.What.EXPIRY)
        assertTrue(x.allDay)
        assertEquals(20160, x.reminderMinutes)
        listOf(e, x).forEach { ev -> assertFalse((ev.title + ev.notes + ev.location.orEmpty()).contains("SECRET123")) }
    }

    @Test
    fun sendOnceCarriesTheCardAndNeverAnIdCard() {
        val i = card("Cinema club", front = byteArrayOf(3, 3, 3))
        val text = WalletData.sendText(c, i)
        assertTrue(text.startsWith(WalletData.SEND_PREFIX))
        store.delete(i.id)
        assertEquals(c.resources.getQuantityString(R.plurals.w_imported, 1, 1), WalletData.importText(c, text))
        val back = store.all().single { it.name == "Cinema club" }
        assertTrue(store.file(back.front)!!.readBytes().contentEquals(byteArrayOf(3, 3, 3)))
        assertEquals("private", back.share)
        // not ours: left alone
        assertNull(WalletData.importText(c, "just some words"))
        // an ID card can't be sent at all
        val id = card("Licence", WalletItem.ID)
        assertTrue(runCatching { WalletData.sendText(c, id) }.isFailure)
    }

    @Test
    fun refusalsAreSaidPlainly() {
        assertNull(WalletSync.refusal(c, null))
        assertEquals(c.getString(R.string.w_sync_full), WalletSync.refusal(c, "full"))
        assertEquals(c.getString(R.string.w_sync_too_big), WalletSync.refusal(c, "too-big"))
        assertEquals(c.getString(R.string.w_sync_refused), WalletSync.refusal(c, "something-new"))
    }

    @Test
    fun recordsAreTheSameCardsAsPlentyConnectGets() {
        val i = card("Petrol")
        val r: JsonObject = WalletSyncSource.records(c, WalletSync.WALLET)[i.id]!!
        val server = i.serverData()
        server.keys.filter { it !in setOf("front", "back", "pass") }.forEach { k -> assertEquals(k, server[k], r[k]) }
    }
}
