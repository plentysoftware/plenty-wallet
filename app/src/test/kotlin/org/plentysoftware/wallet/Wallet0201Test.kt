package org.plentysoftware.wallet

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.plentysoftware.connect.ConnectProblem
import org.plentysoftware.settings.PlentySettingsFile
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/**
 * 0.20.1: Wallet's settings reach a new phone (every one, with its default), a file can only turn the ID card
 * settings on, this phone's own settings stay here, the server's reasons for a card it didn't take, and plain http
 * for your own network (Move to a new phone).
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class Wallet0201Test {
    private lateinit var c: Context

    @Before
    fun fresh() {
        c = ApplicationProvider.getApplicationContext()
        c.getSharedPreferences(WalletPrefs.FILE, Context.MODE_PRIVATE).edit().clear().commit()
        WalletPrefs.register()
    }

    private fun prefs() = c.getSharedPreferences(WalletPrefs.FILE, Context.MODE_PRIVATE)

    /** A plain settings file with just Wallet's part. */
    private fun file(vararg values: Pair<String, Any>): JSONObject {
        val w = JSONObject()
        values.forEach { (k, v) -> w.put(k, v) }
        return JSONObject().put("plenty_settings", 1).put(WalletPrefs.FILE, w)
    }

    @Test
    fun walletsFileIsRegisteredWithEveryDefault() {
        val src = PlentySettingsFile.sources().single { it.name == WalletPrefs.FILE }
        // every default matches the getter's on a phone that hasn't set anything
        val p = WalletPrefs(c)
        assertEquals(p.brightness, src.defaults["brightness"])
        assertEquals(p.keepScreenOn, src.defaults["screen_on"])
        assertEquals(p.idsPhoneOnly, src.defaults["ids_phone_only"])
        assertEquals(p.lockIds, src.defaults["lock_ids"])
        assertEquals(p.sort, src.defaults["sort"])
        assertEquals(p.look, src.defaults["look"])
        assertEquals(p.groups.joinToString("\n"), src.defaults["groups"])
        assertEquals(p.passReminders, src.defaults["pass_reminders"])
        assertEquals(p.expiryDays, src.defaults["expiry_days"])
        assertEquals(p.passUpdates, src.defaults["pass_updates"])
        assertEquals(p.flightLead, src.defaults["flight_lead"])
        assertEquals(p.eventLead, src.defaults["event_lead"])
        assertEquals(p.giftReminders, src.defaults["gift_reminders"])
        assertEquals(p.giftLow, src.defaults["gift_low"])
        assertEquals(true, src.guarded["lock_ids"])
        assertEquals(true, src.guarded["ids_phone_only"])
    }

    @Test
    fun aNewPhoneTakesEverySetting() {
        val n = PlentySettingsFile.fromJson(c, file(
            "brightness" to false, "screen_on" to false, "look" to "list", "sort" to "name", "groups" to "Fuel\nGym",
            "pass_reminders" to false, "expiry_days" to 30, "pass_updates" to "wifi", "flight_lead" to 240,
            "event_lead" to 60, "gift_reminders" to true, "gift_low" to 20,
        ))
        assertEquals(12, n)
        val p = WalletPrefs(c)
        assertFalse(p.brightness)
        assertFalse(p.keepScreenOn)
        assertEquals("list", p.look)
        assertEquals("name", p.sort)
        assertEquals(listOf("Fuel", "Gym"), p.groups)
        assertFalse(p.passReminders)
        assertEquals(30, p.expiryDays)
        assertEquals("wifi", p.passUpdates)
        assertEquals(240, p.flightLead)
        assertEquals(60, p.eventLead)
        assertTrue(p.giftReminders)
        assertEquals(20, p.giftLow)
    }

    @Test
    fun choicesWalletDoesntHaveAreLeftOut() {
        PlentySettingsFile.fromJson(c, file("look" to "spiral", "sort" to "colour", "pass_updates" to "always", "groups" to "x".repeat(200)))
        assertFalse(prefs().contains("look"))
        assertFalse(prefs().contains("sort"))
        assertFalse(prefs().contains("pass_updates"))
        assertFalse(prefs().contains("groups"))
        // and a number out of range on the phone already (an older file) is kept in range when it's read
        prefs().edit().putInt("flight_lead", -50).putInt("expiry_days", 100_000).commit()
        assertEquals(0, WalletPrefs(c).flightLead)
        assertEquals(365, WalletPrefs(c).expiryDays)
    }

    @Test
    fun aFileNeverTurnsTheIdCardLockOff() {
        // a new phone (on by default) and a phone with it on: off never comes in
        PlentySettingsFile.fromJson(c, file("lock_ids" to false))
        assertTrue(WalletPrefs(c).lockIds)
        assertFalse(prefs().contains("lock_ids"))
        WalletPrefs(c).lockIds = true
        PlentySettingsFile.fromJson(c, file("lock_ids" to false))
        assertTrue(WalletPrefs(c).lockIds)
        // off here: a file may turn it on
        WalletPrefs(c).lockIds = false
        PlentySettingsFile.fromJson(c, file("lock_ids" to true))
        assertTrue(WalletPrefs(c).lockIds)
    }

    @Test
    fun aFileOnlyTurnsKeepIdCardsOnThisPhoneOn() {
        WalletPrefs(c).idsPhoneOnly = true
        PlentySettingsFile.fromJson(c, file("ids_phone_only" to false))
        assertTrue(WalletPrefs(c).idsPhoneOnly)
        WalletPrefs(c).idsPhoneOnly = false
        PlentySettingsFile.fromJson(c, file("ids_phone_only" to true))
        assertTrue(WalletPrefs(c).idsPhoneOnly)
        // a new phone takes it on too
        prefs().edit().clear().commit()
        PlentySettingsFile.fromJson(c, file("ids_phone_only" to true))
        assertTrue(WalletPrefs(c).idsPhoneOnly)
    }

    @Test
    fun thisPhonesOwnSettingsStayHere() {
        val p = WalletPrefs(c)
        p.filter = "Fuel"
        p.idsMadeLocal = setOf("a1", "b2")
        p.setReminded("pass-x-123")
        p.look = "list"
        val out = PlentySettingsFile.toJson(c).getJSONObject(WalletPrefs.FILE)
        assertTrue(out.has("look"))
        assertFalse(out.has("filter"))
        assertFalse(out.has("ids_made_local"))
        assertFalse(out.has("reminded_pass-x-123"))
        // and never taken from a file
        prefs().edit().clear().commit()
        PlentySettingsFile.fromJson(c, file("filter" to "Gym", "ids_made_local" to JSONArray(listOf("z9")), "reminded_pass-y-1" to true))
        assertFalse(prefs().contains("filter"))
        assertFalse(prefs().contains("ids_made_local"))
        assertFalse(prefs().contains("reminded_pass-y-1"))
    }

    @Test
    fun theServersReasonInPlainWordsWithTheCard() {
        fun problem(code: String, message: String? = null) = ConnectProblem.of(buildJsonObject {
            put("ok", false)
            put("error", code)
            if (message != null) put("message", message)
        }, "c1", WalletSync.WALLET, "")!!
        val card = WalletItem(name = "Flybuys")
        val other = WalletItem(name = "Gym")
        val one = WalletSync.refusals(c, listOf(card to problem("too-big")))!!
        assertTrue(one.startsWith("Flybuys: "))
        assertTrue(one.contains(c.getString(R.string.w_sync_too_big)))
        // a reason Wallet doesn't know yet: the server's own words
        val said = WalletSync.refusals(c, listOf(card to problem("on-holiday", "The server is being moved.")))!!
        assertTrue(said.contains("The server is being moved."))
        // more than one: how many more
        val two = WalletSync.refusals(c, listOf(card to problem("full"), other to problem("full")))!!
        assertTrue(two.contains(c.resources.getQuantityString(R.plurals.w_sync_more, 1, 1)))
        // nothing to say: nothing shown
        assertNull(WalletSync.refusals(c, emptyList()))
        assertNull(WalletSync.refusal(c, "conflict"))
        assertNotNull(WalletSync.refusal(c, "unknown"))
    }

    @Test
    fun plainHttpForYourOwnNetwork() {
        // Move to a new phone receives over your Wi-Fi with plain http: Android blocks that unless the app says so
        val manifest = File("src/main/AndroidManifest.xml").readText()
        assertTrue(manifest.contains("android:networkSecurityConfig=\"@xml/w_network_security\""))
        val config = File("src/main/res/xml/w_network_security.xml").readText()
        assertTrue(config.contains("cleartextTrafficPermitted=\"true\""))
    }
}
