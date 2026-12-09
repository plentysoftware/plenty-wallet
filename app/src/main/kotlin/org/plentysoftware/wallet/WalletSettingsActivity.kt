package org.plentysoftware.wallet

import android.content.Intent
import android.os.Build
import android.os.Bundle
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/** Plenty Wallet's settings: the wallet's own pages first, then the pages every Plenty app has. */
class WalletSettingsActivity : WalletBaseActivity() {
    private lateinit var screen: PlentySettingsScreen
    private val prefs by lazy { WalletPrefs(this) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row -> if (SharedPages.changesLook(row, this)) recreate() }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
    }

    private fun s(id: Int) = getString(id)

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        SHOWING -> showing()
        GROUPS -> groups()
        REMINDERS -> reminders()
        UPDATES -> updates()
        DATA -> yourData()
        SharedPages.PRIVACY -> SharedPages.privacy(this, { screen.draw() }, listOf(
            SettingsSection(s(R.string.w_kind_id), listOf(
                SettingsRow.Toggle(s(R.string.w_lock_ids), s(R.string.w_lock_ids_info), get = { prefs.lockIds }, set = { setLockIds(it) }),
                SettingsRow.Toggle(s(R.string.w_ids_phone_only), s(R.string.w_ids_phone_only_info), get = { prefs.idsPhoneOnly }, set = { setIdsPhoneOnly(it) }),
                SettingsRow.Note(s(if (prefs.idsPhoneOnly) R.string.w_id_private_phone else R.string.w_id_private)),
            )),
            SettingsSection(s(R.string.w_s_leaves), listOf(SettingsRow.Note(s(R.string.w_leaves_text)))),
        ))
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = listOf(WalletSync.WALLET to s(R.string.w_sync_kind)),
            syncNow = {
                toast(org.fossify.commons.R.string.plenty_connect_syncing)
                WalletSync.maybeSync(this, force = true) { problem ->
                    runOnUiThread {
                        toast(problem ?: s(org.fossify.commons.R.string.plenty_connect_sync_done))
                        if (!isDestroyed) screen.draw()
                    }
                }
            },
            redraw = { screen.draw() },
        )
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        return SharedPages.main(
            context = this,
            icon = R.drawable.w_ic_wallet,
            description = s(R.string.w_settings_desc),
            backupRows = org.plentysoftware.share.PlentyBackups.rows(this) { screen.draw() },
            // the wallet's own settings, third on the page like every Plenty app's (no words under the rows)
            appSections = listOf(
                SettingsSection(
                    s(R.string.w_wallet), listOf(
                        SettingsRow.Page(s(R.string.w_p_showing), R.drawable.w_ic_card, SHOWING),
                        SettingsRow.Page(s(R.string.w_p_groups), R.drawable.w_ic_folder, GROUPS),
                        SettingsRow.Page(s(R.string.w_p_updates), R.drawable.w_ic_ticket, UPDATES),
                    )
                ),
            ),
            // one Notifications page: Wallet's reminders, then Android's notification settings last
            notificationsPage = REMINDERS,
            // import and export live inside Your data (Choose what to export opens Wallet's own picker)
            dataPage = DATA,
            helpUrl = "$REPO#help",
            about = about(),
        )
    }

    /** The shared About page, with the projects Plenty Wallet borrows from. */
    private fun about() = SharedPages.AboutInfo(
        sourceUrl = REPO,
        whatsNewUrl = "$REPO/releases",
        credits = listOf(
            s(R.string.w_credit_catima) to "https://github.com/CatimaLoyalty/Android",
            s(R.string.w_credit_fosswallet) to "https://github.com/SeineEloquenz/fosswallet",
            s(R.string.w_credit_zxing) to "https://github.com/zxing/zxing",
        ),
    )

    private fun showing() = SettingsPage(SHOWING, s(R.string.w_p_showing), R.drawable.w_ic_card, s(R.string.w_p_showing_desc), listOf(
        SettingsSection(s(R.string.w_s_at_the_till), listOf(
            SettingsRow.Toggle(s(R.string.w_brightness), s(R.string.w_brightness_info), get = { prefs.brightness }, set = { prefs.brightness = it }),
            SettingsRow.Toggle(s(R.string.w_screen_on), s(R.string.w_screen_on_info), get = { prefs.keepScreenOn }, set = { prefs.keepScreenOn = it }),
        )),
        SettingsSection(s(R.string.w_s_your_cards), listOf(
            SettingsRow.Choice(s(R.string.w_look), s(R.string.w_look_info),
                options = { listOf("stack" to s(R.string.w_look_stack), "list" to s(R.string.w_look_list)) }, get = { prefs.look }, set = { prefs.look = it }),
            SettingsRow.Choice(s(R.string.w_sort), null,
                options = { listOf("used" to s(R.string.w_sort_used), "name" to s(R.string.w_sort_name), "added" to s(R.string.w_sort_added)) },
                get = { prefs.sort }, set = { prefs.sort = it }),
        )),
    ))

    private fun groups(): SettingsPage {
        val store = WalletStore.get(this)
        val rows = ArrayList<SettingsRow>()
        store.groups().forEach { g ->
            val count = store.all().count { it.group == g }
            rows += SettingsRow.Action(g, value = { resources.getQuantityString(R.plurals.w_n_cards, count, count) }) { a ->
                PlentyDialogs.choose(a, g, null, listOf(
                    PlentyChoice(s(R.string.w_rename)) { rename(g) },
                    PlentyChoice(s(R.string.w_remove_group), s(R.string.w_remove_group_info), danger = true) {
                        prefs.groups = prefs.groups - g
                        store.all().filter { it.group == g && it.isMine }.forEach { store.put(it.copy(group = "")) }
                        WalletSync.soon(this)
                        screen.draw()
                    },
                ))
            }
        }
        rows += SettingsRow.Action(s(R.string.w_new_group), icon = R.drawable.w_ic_add) { CardMenu.newGroup(this) { screen.draw() } }
        return SettingsPage(GROUPS, s(R.string.w_p_groups), R.drawable.w_ic_folder, s(R.string.w_p_groups_desc), listOf(SettingsSection(null, rows)))
    }

    private fun rename(old: String) {
        PlentyDialogs.ask(this, s(R.string.w_rename), s(R.string.w_group_name), initial = old, yes = s(R.string.w_save)) { typed ->
            val g = typed.trim().take(30)
            if (g.isEmpty() || g == old) return@ask
            prefs.groups = prefs.groups.map { if (it == old) g else it }.let { if (g in it) it else it + g }.distinct()
            val store = WalletStore.get(this)
            store.all().filter { it.group == old && it.isMine }.forEach { store.put(it.copy(group = g)) }
            WalletSync.soon(this)
            screen.draw()
        }
    }

    /**
     * Turning the ID card lock off asks for your fingerprint, face or PIN first (otherwise anyone holding the phone
     * could switch it off and open your licence). Turning it on just turns it on.
     */
    private fun setLockIds(on: Boolean) {
        if (on || !prefs.lockIds) {
            prefs.lockIds = on
            return
        }
        val any = WalletItem(kind = WalletItem.ID, name = s(R.string.w_lock_ids))
        IdLock.ask(this, any) {
            prefs.lockIds = false
            screen.draw()
        }
        // until it's answered, the switch shows on (drawn again once the tap has finished)
        window.decorView.post { if (!isDestroyed) screen.draw() }
    }

    /**
     * Keep ID cards on this phone only. Turning it on says what it means first (the server's copies go, and a new
     * phone won't get them back), then takes them off at the next sync. Turning it off puts them back on your account.
     */
    private fun setIdsPhoneOnly(on: Boolean) {
        if (!on) {
            WalletStore.get(this).applyIdsPhoneOnly(false)
            WalletSync.soon(this)
            window.decorView.post { if (!isDestroyed) screen.draw() }
            return
        }
        org.plentysoftware.ui.PlentyDialogs.show(this, s(R.string.w_ids_phone_only), s(R.string.w_ids_phone_only_confirm),
            s(R.string.w_ids_phone_only_yes), {
                WalletStore.get(this).applyIdsPhoneOnly(true)
                WalletSync.soon(this)
                screen.draw()
            }, s(android.R.string.cancel))
        // until it's answered, the switch shows off
        window.decorView.post { if (!isDestroyed) screen.draw() }
    }

    private val askNotifications = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { screen.draw() }

    private fun leadLabel(m: Int) = if (m % 60 == 0) resources.getQuantityString(R.plurals.w_hours_before, m / 60, m / 60) else getString(R.string.w_minutes_before, m)

    /** Notifications: what Wallet reminds you about, then Android's own settings for its notifications (the shared page's shape). */
    private fun reminders() = SharedPages.notifications(this, REMINDERS, s(R.string.w_reminders_desc), listOf<SettingsSection>(
        SettingsSection(null, listOfNotNull(
            if (!WalletWork.canNotify(this)) SettingsRow.Action(s(R.string.w_allow_notifications), s(R.string.w_allow_notifications_info)) { needNotifications() } else null,
        )),
        SettingsSection(s(R.string.w_s_passes), listOf(
            SettingsRow.Toggle(s(R.string.w_remind_passes), s(R.string.w_remind_passes_info), get = { prefs.passReminders }, set = {
                prefs.passReminders = it
                if (it) needNotifications()
                ensureBackgroundThread { PassAlarms.schedule(this) }
            }),
            SettingsRow.Choice(s(R.string.w_lead_flight), s(R.string.w_lead_flight_info),
                options = { listOf(60, 120, 180, 240).map { it to leadLabel(it) } },
                get = { prefs.flightLead }, set = { prefs.flightLead = it; ensureBackgroundThread { PassAlarms.schedule(this) } },
                visible = { prefs.passReminders }),
            SettingsRow.Choice(s(R.string.w_lead_event), s(R.string.w_lead_event_info),
                options = { listOf(30, 60, 120, 180).map { it to leadLabel(it) } },
                get = { prefs.eventLead }, set = { prefs.eventLead = it; ensureBackgroundThread { PassAlarms.schedule(this) } },
                visible = { prefs.passReminders }),
        )),
        SettingsSection(s(R.string.w_s_cards), listOf(
            SettingsRow.Choice(s(R.string.w_remind_expiry_row), s(R.string.w_remind_expiry_info),
                options = { listOf(0 to s(R.string.w_never), 7 to s(R.string.w_week_before), 14 to s(R.string.w_two_weeks_before), 30 to s(R.string.w_month_before)) },
                get = { prefs.expiryDays }, set = { prefs.expiryDays = it; if (it > 0) needNotifications() }),
        )),
        SettingsSection(s(R.string.w_s_gift_cards), listOf(
            SettingsRow.Toggle(s(R.string.w_remind_gift), s(R.string.w_remind_gift_info), get = { prefs.giftReminders }, set = {
                prefs.giftReminders = it
                if (it) needNotifications()
            }),
            // amounts in the money chosen in Format (Language and region)
            SettingsRow.Choice(s(R.string.w_gift_low), s(R.string.w_gift_low_info),
                options = { listOf(5, 10, 20, 50).map { it to getString(R.string.w_gift_low_at, WalletFormat.money(this, it)) } },
                get = { prefs.giftLow }, set = { prefs.giftLow = it }, visible = { prefs.giftReminders }),
        )),
    ).filter { it.rows.isNotEmpty() })

    /**
     * Your data: the family's page (Choose what to export opens Wallet's own picker through
     * [WalletData.pickExport]), with the other apps' files Wallet reads and writes as its own section.
     */
    private fun yourData() = SharedPages.yourData(this, listOf(
        SettingsSection(s(R.string.w_ie_apps), listOf(
            SettingsRow.Note(s(R.string.w_data_apps_note)),
            SettingsRow.Action(s(R.string.w_data_apps_row), s(R.string.w_data_apps_row_info), icon = R.drawable.w_ic_import) {
                it.startActivity(Intent(it, ImportExportActivity::class.java))
            },
        )),
    ), DATA)

    private fun needNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && !WalletWork.canNotify(this)) askNotifications.launch(android.Manifest.permission.POST_NOTIFICATIONS)
    }

    private fun updates() = SettingsPage(UPDATES, s(R.string.w_p_updates), R.drawable.w_ic_ticket, s(R.string.w_p_updates_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Choice(s(R.string.w_p_updates), s(R.string.w_updates_info),
                options = { listOf("any" to s(R.string.w_updates_any), "wifi" to s(R.string.w_updates_wifi), "off" to s(R.string.w_updates_off)) },
                get = { prefs.passUpdates }, set = { prefs.passUpdates = it }),
            SettingsRow.Action(s(R.string.w_update_now), s(R.string.w_update_now_info)) {
                toast(R.string.w_checking)
                ensureBackgroundThread {
                    val was = prefs.passUpdates
                    // asked for now: check whatever the connection
                    prefs.passUpdates = "any"
                    val n = try { PassUpdates.updateAll(this, quiet = true) } finally { prefs.passUpdates = was }
                    // said in a box that stays (a toast is easy to miss)
                    runOnUiThread {
                        if (!isDestroyed) PlentyDialogs.show(this, s(R.string.w_update_now), resources.getQuantityString(R.plurals.w_n_updated, n, n), s(android.R.string.ok), {})
                    }
                }
            },
            SettingsRow.Note(s(R.string.w_updates_privacy)),
        )),
    ))

    companion object {
        const val SHOWING = "showing"
        const val GROUPS = "groups"
        const val REMINDERS = "reminders"
        const val UPDATES = "updates"
        const val DATA = "wallet_data"
        const val REPO = "https://github.com/plentysoftware/plenty-wallet"
    }
}
