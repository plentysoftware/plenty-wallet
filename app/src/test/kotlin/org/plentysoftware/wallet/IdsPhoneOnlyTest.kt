package org.plentysoftware.wallet

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/**
 * Keep ID cards on this phone only, on the real store: what becomes phone-only, what's sent, what the server's copy
 * can and can't do to the phone's, and turning it off again. (The sync itself sends a phone-only card as "deleted"
 * with no data, and never sends a phone-only card the server hasn't had: see WalletSync.sendCards.)
 */
@RunWith(RobolectricTestRunner::class)
// a plain Application: the store on its own, without the app starting its background work
@Config(sdk = [34], application = android.app.Application::class)
class IdsPhoneOnlyTest {
    private lateinit var c: Context
    private lateinit var store: WalletStore
    private lateinit var prefs: WalletPrefs

    @Before
    fun fresh() {
        c = ApplicationProvider.getApplicationContext()
        WalletStore::class.java.getDeclaredField("instance").apply { isAccessible = true }.set(null, null)
        store = WalletStore.get(c)
        prefs = WalletPrefs(c)
    }

    private fun data(kind: String, name: String, number: String, front: String = "") =
        Json.parseToJsonElement("""{"kind":"$kind","name":"$name","number":"$number","front":"$front"}""") as JsonObject

    /** As if synced: on the server at [rev], nothing waiting to go. */
    private fun synced(id: String, kind: String, name: String, number: String, rev: Long = 5) {
        store.fromServer(id, rev, false, "", data(kind, name, number))
    }

    @Test
    fun offByDefaultAndIdCardsSyncAsBefore() {
        assertFalse(prefs.idsPhoneOnly)
        store.put(WalletItem(id = "lic", kind = WalletItem.ID, name = "Driver licence", number = "123"))
        val i = store.get("lic")!!
        assertFalse(i.local)
        assertTrue(i.dirty)
        assertEquals("private", i.share)
    }

    @Test
    fun turningItOnMakesYourIdCardsPhoneOnlyAndLeavesOtherCards() {
        synced("lic", WalletItem.ID, "Driver licence", "123")
        synced("med", WalletItem.ID, "Medicare", "456")
        synced("shop", WalletItem.CARD, "FreshMart", "789")
        store.applyIdsPhoneOnly(true)
        listOf("lic", "med").forEach { id ->
            val i = store.get(id)!!
            assertTrue("$id phone-only", i.local)
            // waiting to go up as a delete (rev > 0): the server's copy is taken off at the next sync
            assertTrue(i.dirty)
            assertTrue(i.rev > 0)
            assertEquals("", i.frontHash)
            assertEquals("123".takeIf { id == "lic" } ?: "456", i.number) // the phone's copy is untouched
        }
        val shop = store.get("shop")!!
        assertFalse(shop.local)
        assertFalse(shop.dirty)
    }

    @Test
    fun newIdCardsWhileOnAreNeverSent() {
        prefs.idsPhoneOnly = true
        store.put(WalletItem(id = "new", kind = WalletItem.ID, name = "Passport", number = "PA1"))
        val i = store.get("new")!!
        assertTrue(i.local)
        assertEquals(0L, i.rev) // never on the server, so nothing is sent at all
        // other cards still sync
        store.put(WalletItem(id = "card", kind = WalletItem.CARD, name = "Library", number = "9"))
        assertFalse(store.get("card")!!.local)
    }

    @Test
    fun theServersCopyCantTouchThePhonesCopy() {
        synced("lic", WalletItem.ID, "Driver licence", "123")
        store.applyIdsPhoneOnly(true)
        store.markSent("lic", 6, store.get("lic")!!)
        // the server's echo of the removal, and a change from another phone: neither touches this phone's card
        store.fromServer("lic", 6, true, "", null)
        assertNotNull(store.get("lic"))
        store.fromServer("lic", 7, false, "", data(WalletItem.ID, "Driver licence", "999"))
        assertEquals("123", store.get("lic")!!.number)
        assertTrue(store.get("lic")!!.local)
    }

    @Test
    fun anIdCardFromTheServerWaitsForItsPhotosBeforeComingOff() {
        prefs.idsPhoneOnly = true
        // from your other phone, with a photo not downloaded yet
        store.fromServer("other", 3, false, "", data(WalletItem.ID, "Licence (old phone)", "321", front = "abc"))
        assertFalse(store.sweepIdsPhoneOnly())
        assertFalse(store.get("other")!!.local)
        assertEquals("abc", store.get("other")!!.frontHash)
        // the photo arrives: now it can come off the server
        store.gotFile("other", "front", byteArrayOf(1, 2, 3))
        assertTrue(store.sweepIdsPhoneOnly())
        val i = store.get("other")!!
        assertTrue(i.local)
        assertTrue(i.front.isNotEmpty())
        assertTrue(store.file(i.front)!!.exists())
    }

    @Test
    fun turningItOffPutsBackOnlyWhatItMadePhoneOnly() {
        synced("lic", WalletItem.ID, "Driver licence", "123")
        synced("mine", WalletItem.ID, "Work ID", "77")
        // you'd set this one to this phone only yourself, before
        store.setPlace("mine", "private", true)
        store.markSent("mine", 6, store.get("mine")!!)
        store.applyIdsPhoneOnly(true)
        store.markSent("lic", 6, store.get("lic")!!)
        store.applyIdsPhoneOnly(false)
        val lic = store.get("lic")!!
        assertFalse(lic.local)
        assertTrue(lic.dirty) // goes back up, photos and all
        assertTrue(store.get("mine")!!.local)
        assertTrue(prefs.idsMadeLocal.isEmpty())
    }

    @Test
    fun anIdCardTakenOffByAnotherPhoneGoesToTheBin() {
        synced("lic", WalletItem.ID, "Driver licence", "123")
        store.fromServer("lic", 6, true, "", null)
        assertNull(store.get("lic"))
        val inBin = org.plentysoftware.bin.PlentyBin.all(c).filter { it.kind == WalletStore.BIN }
        assertEquals(1, inBin.size)
        assertTrue(store.restoreFromBin(inBin[0].data))
        assertEquals("123", store.get("lic")!!.number)
    }

    @Test
    fun otherCardsDeletedOnTheServerGoAsBefore() {
        synced("shop", WalletItem.CARD, "FreshMart", "789")
        store.fromServer("shop", 6, true, "", null)
        assertNull(store.get("shop"))
        assertTrue(org.plentysoftware.bin.PlentyBin.all(c).none { it.kind == WalletStore.BIN })
    }
}
