package org.plentysoftware.wallet

import android.content.Context
import android.provider.CalendarContract
import androidx.test.core.app.ApplicationProvider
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
import java.math.BigDecimal
import java.util.TimeZone

/** 0.6.0: gift card balances, Add to calendar, the on-the-day reminder's timing, Quick Settings, tickets, exports. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = android.app.Application::class)
class Wallet060Test {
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

    // ------------------------------------------------------------------ balances

    @Test
    fun balanceWorksEitherWay() {
        val was = BigDecimal("50")
        // spent $22.50 → $27.50 left; $22.50 left → $27.50 spent
        assertEquals("27.50", Balance.write(Balance.leftAfter(was, BigDecimal("22.50")), true))
        assertEquals("27.50", Balance.write(Balance.spentFor(was, BigDecimal("22.50")), true))
        // never under nothing
        assertEquals("0.00", Balance.write(Balance.leftAfter(was, BigDecimal("80")), true))
        assertEquals("0.00", Balance.write(Balance.spentFor(was, BigDecimal("60")), true))
        // points stay whole
        assertEquals("1200", Balance.write(Balance.leftAfter(BigDecimal("1240"), BigDecimal("40")), false))
        assertEquals("12.5", Balance.write(BigDecimal("12.50"), false))
    }

    @Test
    fun balancesAreReadTheWayPeopleTypeThem() {
        assertEquals(BigDecimal("1240"), Balance.parse("1,240"))
        assertEquals(BigDecimal("25.50"), Balance.parse("$25.50"))
        assertEquals(BigDecimal("25"), Balance.parse(" 25 "))
        assertNull(Balance.parse(""))
        assertNull(Balance.parse("lots"))
        assertNull(Balance.parse("-5"))
    }

    @Test
    fun onlyMoneyCardsAreLow() {
        val gift = WalletItem(name = "Gift", balance = "8.00", unit = "AUD")
        assertTrue(gift.isMoney)
        assertTrue(Balance.isLow(gift, 10))
        assertFalse(Balance.isLow(gift, 5))
        // empty is used up, not low
        assertFalse(Balance.isLow(gift.copy(balance = "0.00"), 10))
        // points aren't money
        assertFalse(Balance.isLow(WalletItem(name = "Points", balance = "8", unit = "points"), 10))
    }

    // ------------------------------------------------------------------ settings

    @Test
    fun defaults() {
        assertEquals("any", prefs.passUpdates)
        assertFalse(prefs.giftReminders)
        assertEquals(10, prefs.giftLow)
        assertEquals(180, prefs.flightLead)
        assertEquals(120, prefs.eventLead)
        // someone who picked Wi-Fi keeps it
        prefs.passUpdates = "wifi"
        assertEquals("wifi", WalletPrefs(c).passUpdates)
    }

    // ------------------------------------------------------------------ calendar

    @Test
    fun calendarOffersWhatACardHas() {
        assertEquals(emptyList<WalletCalendar.What>(), WalletCalendar.choices(WalletItem(name = "Plain")))
        assertEquals(listOf(WalletCalendar.What.EVENT), WalletCalendar.choices(WalletItem(name = "Game", whenAt = 1_000L)))
        assertEquals(listOf(WalletCalendar.What.EVENT, WalletCalendar.What.EXPIRY),
            WalletCalendar.choices(WalletItem(name = "Both", whenAt = 1_000L, expiry = 2_000L)))
    }

    @Test
    fun anExpiryIsAnAllDayEventOnTheRightDay() {
        // 11 pm on 30 June in Canberra is 1 pm UTC the same day; 1 am on 1 July there is still 30 June in UTC
        val brisbane = TimeZone.getTimeZone("Australia/Brisbane")
        val cal = java.util.Calendar.getInstance(brisbane).apply { clear(); set(2027, 6, 1, 1, 0) }
        val start = WalletCalendar.allDayStart(cal.timeInMillis, brisbane)
        val utc = java.util.Calendar.getInstance(TimeZone.getTimeZone("UTC")).apply { timeInMillis = start }
        assertEquals(2027, utc.get(java.util.Calendar.YEAR))
        assertEquals(6, utc.get(java.util.Calendar.MONTH))
        assertEquals(1, utc.get(java.util.Calendar.DAY_OF_MONTH))
        assertEquals(0, utc.get(java.util.Calendar.HOUR_OF_DAY))
    }

    @Test
    fun calendarEventsCarryNoNumbers() {
        val gift = WalletItem(name = "Bunnings gift card", number = "6280001234567", balance = "40.00", unit = "AUD", expiry = 1_800_000_000_000L)
        val i = WalletCalendar.intent(c, gift, WalletCalendar.What.EXPIRY)
        assertTrue(i.getBooleanExtra(CalendarContract.EXTRA_EVENT_ALL_DAY, false))
        assertEquals("Bunnings gift card runs out", i.getStringExtra(CalendarContract.Events.TITLE))
        val all = i.extras!!.keySet().joinToString { k -> "${i.extras!!.get(k)}" }
        assertFalse(all.contains("6280001234567"))
        assertTrue(i.getStringExtra(CalendarContract.Events.DESCRIPTION)!!.contains("40"))

        val game = WalletItem(name = "Cowboys v Broncos", number = "NRL-1", whenAt = 1_800_000_000_000L, where = "Queensland Country Bank Stadium")
        val e = WalletCalendar.intent(c, game, WalletCalendar.What.EVENT)
        assertEquals(1_800_000_000_000L, e.getLongExtra(CalendarContract.EXTRA_EVENT_BEGIN_TIME, 0))
        assertEquals("Queensland Country Bank Stadium", e.getStringExtra(CalendarContract.Events.EVENT_LOCATION))
        assertFalse(e.extras!!.keySet().joinToString { k -> "${e.extras!!.get(k)}" }.contains("NRL-1"))
    }

    // ------------------------------------------------------------------ on the day

    @Test
    fun theReminderIsSetForTheLeadTimeBefore() {
        val now = 1_800_000_000_000L
        store.put(WalletItem(id = "game", kind = WalletItem.PASS, name = "Game", whenAt = now + 10 * 3600_000L))
        store.put(WalletItem(id = "later", kind = WalletItem.PASS, name = "Later", whenAt = now + 30 * 3600_000L))
        // two hours before the game (it isn't a flight)
        assertEquals(now + 8 * 3600_000L, PassAlarms.next(c, now))
        prefs.eventLead = 60
        assertEquals(now + 9 * 3600_000L, PassAlarms.next(c, now))
        // once it's been reminded, the next one
        prefs.setReminded("pass-game-${now + 10 * 3600_000L}")
        assertEquals(now + 29 * 3600_000L, PassAlarms.next(c, now))
        // turned off: nothing
        prefs.passReminders = false
        assertNull(PassAlarms.next(c, now))
    }

    @Test
    fun archivedAndPastPassesAreNotReminded() {
        val now = 1_800_000_000_000L
        store.put(WalletItem(id = "old", kind = WalletItem.PASS, name = "Old", whenAt = now - 3600_000L))
        store.put(WalletItem(id = "arch", kind = WalletItem.PASS, name = "Archived", whenAt = now + 3600_000L, archived = true))
        assertNull(PassAlarms.next(c, now))
    }

    @Test
    fun giftRemindersOnlyWhenTurnedOn() {
        store.put(WalletItem(id = "g", name = "Gift", balance = "6.00", unit = "AUD"))
        WalletWork.remind(c)
        assertFalse(prefs.reminded("low-g-6.00"))
        prefs.giftReminders = true
        WalletWork.remind(c)
        assertTrue(prefs.reminded("low-g-6.00"))
    }

    // ------------------------------------------------------------------ Quick Settings

    @Test
    fun theTilePicksTodaysPassThenAStarredCard() {
        val now = 1_800_000_000_000L
        val plain = WalletItem(id = "a", name = "Most used")
        val starred = WalletItem(id = "b", name = "Starred", starred = true)
        val id = WalletItem(id = "c", kind = WalletItem.ID, name = "Licence", starred = true)
        val flight = WalletItem(id = "d", kind = WalletItem.PASS, name = "Flight", whenAt = now + 2 * 3600_000L)
        val nextWeek = WalletItem(id = "e", kind = WalletItem.PASS, name = "Next week", whenAt = now + 7 * 86_400_000L)
        assertEquals("d", QuickCard.pick(listOf(id, plain, starred, flight, nextWeek), now)?.id)
        assertEquals("b", QuickCard.pick(listOf(id, plain, starred, nextWeek), now)?.id)
        assertEquals("a", QuickCard.pick(listOf(id, plain), now)?.id)
        // an ID card is never the quick card
        assertNull(QuickCard.pick(listOf(id), now))
    }

    // ------------------------------------------------------------------ tickets

    @Test
    fun aTicketPageGivesOneTicketUnlessItHoldsSeveral() {
        val qr = Barcodes.Found("TICKET-1", "QR_CODE")
        val line = Barcodes.Found("1234567890", "CODE_128")
        assertEquals(listOf(qr), BarcodeImages.ticketsOn(listOf(qr, line)))
        val qr2 = Barcodes.Found("TICKET-2", "QR_CODE")
        assertEquals(listOf(qr, qr2), BarcodeImages.ticketsOn(listOf(qr, qr2, line)))
        assertEquals(listOf(line), BarcodeImages.ticketsOn(listOf(line)))
    }

    @Test
    fun severalTicketsAreNumbered() {
        val t = listOf(
            BarcodeImages.Ticket(Barcodes.Found("A", "QR_CODE"), byteArrayOf(1), 1),
            BarcodeImages.Ticket(Barcodes.Found("B", "QR_CODE"), byteArrayOf(2), 2),
        )
        val made = Tickets.incoming(c, t, Tickets.title("Cowboys_v_Broncos-tickets.pdf"))
        assertEquals(listOf("Cowboys v Broncos tickets · 1 of 2", "Cowboys v Broncos tickets · 2 of 2"), made.map { it.item.name })
        assertTrue(made.all { it.item.kind == WalletItem.PASS && it.front != null })
        assertEquals("Tickets", made[0].item.group)
        assertEquals("Ticket", Tickets.incoming(c, t.take(1), "")[0].item.name)
    }

    @Test
    fun picturesNamedByTheCameraDontNameTheCard() {
        assertEquals("", Tickets.pictureName("Screenshot_20261206-101112.png"))
        assertEquals("", Tickets.pictureName("PXL_20261206_101112.jpg"))
        assertEquals("", Tickets.pictureName("20261206_101112.jpg"))
        assertEquals("Coffee club card", Tickets.pictureName("Coffee club card.jpg"))
    }

    @Test
    fun aPictureFileImportsItsBarcodes() {
        val m = Barcodes.encode("9300601482214", "EAN_13", 600, 200)!!
        val bmp = android.graphics.Bitmap.createBitmap(m.width + 80, m.height + 80, android.graphics.Bitmap.Config.ARGB_8888)
        bmp.eraseColor(0xFFFFFFFF.toInt())
        for (y in 0 until m.height) for (x in 0 until m.width) if (m.get(x, y)) bmp.setPixel(x + 40, y + 40, 0xFF000000.toInt())
        val out = java.io.ByteArrayOutputStream()
        bmp.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, out)
        val got = WalletImport.read(c, out.toByteArray(), "card.png", "image/png", null)
        assertEquals(1, got.size)
        assertEquals("9300601482214", got[0].item.number)
        assertEquals(WalletItem.CARD, got[0].item.kind)
    }

    // ------------------------------------------------------------------ export a selection

    @Test
    fun aSelectionExportsJustThoseCards() {
        store.put(WalletItem(id = "one", name = "One", number = "1"))
        store.put(WalletItem(id = "two", name = "Two", number = "2"))
        WalletData.only = setOf("two")
        val e = try { WalletData.export(c) } finally { WalletData.only = null }
        val back = WalletBackup.read(PkPass.unzip(e.bytes, 10L * 1024 * 1024))
        assertEquals(listOf("Two"), back.map { it.item.name })
        // and everything again afterwards
        assertEquals(2, WalletBackup.read(PkPass.unzip(WalletData.export(c).bytes, 10L * 1024 * 1024)).size)
        assertNotNull(e.fileName)
    }
}
