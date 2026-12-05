package org.plentysoftware.wallet

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.showPlenty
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
        WIDGET -> widget()
        DATA -> yourData()
        SharedPages.PRIVACY -> SharedPages.privacy(this, { screen.draw() }, listOf(
            SettingsSection(s(R.string.w_kind_id), listOf(
                SettingsRow.Toggle(s(R.string.w_lock_ids), s(R.string.w_lock_ids_info), get = { prefs.lockIds }, set = { setLockIds(it) }),
                SettingsRow.Toggle(s(R.string.w_ids_phone_only), s(R.string.w_ids_phone_only_info), get = { prefs.idsPhoneOnly }, set = { setIdsPhoneOnly(it) }),
                SettingsRow.Note(s(if (prefs.idsPhoneOnly) R.string.w_id_private_phone else R.string.w_id_private)),
            )),
            SettingsSection(s(R.string.w_s_leaves), listOf(SettingsRow.Note(s(R.string.w_leaves_text)))),
        ))
        ABOUT -> about()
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
        val store = WalletStore.get(this)
        return SharedPages.main(
            context = this,
            icon = R.drawable.w_ic_wallet,
            description = s(R.string.w_settings_desc),
            appSections = listOf(
                SettingsSection(
                    s(R.string.w_wallet), listOf(
                        SettingsRow.Page(s(R.string.w_p_showing), R.drawable.w_ic_card, SHOWING, summary = {
                            s(if (prefs.look == "list") R.string.w_look_list else R.string.w_look_stack)
                        }),
                        SettingsRow.Page(s(R.string.w_p_groups), R.drawable.w_ic_folder, GROUPS, summary = { store.groups().take(4).joinToString(", ") }),
                        SettingsRow.Page(s(R.string.w_p_updates), R.drawable.w_ic_ticket, UPDATES, summary = { updatesLabel(prefs.passUpdates) }),
                        SettingsRow.Page(s(R.string.w_p_widget), R.drawable.w_ic_widget, WIDGET),
                    )
                ),
            ),
            // one Notifications page: Wallet's reminders and Android's notification settings together
            notificationRows = listOf(
                SettingsRow.Page(s(R.string.w_notifications), R.drawable.w_ic_bell, REMINDERS, summary = { notifySummary() }),
            ),
            notifications = false,
            // import and export live inside Your data (no second row for them here)
            dataPage = DATA,
            helpUrl = "$REPO#readme",
            aboutPage = ABOUT,
        )
    }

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
                val opts = listOf(s(R.string.w_rename), s(R.string.w_remove_group))
                androidx.appcompat.app.AlertDialog.Builder(a).setTitle(g).setItems(opts.toTypedArray()) { _, n ->
                    if (n == 0) rename(g) else {
                        prefs.groups = prefs.groups - g
                        store.all().filter { it.group == g && it.isMine }.forEach { store.put(it.copy(group = "")) }
                        org.plentysoftware.connect.ConnectSync.soon(this)
                        screen.draw()
                    }
                }.showPlenty(a)
            }
        }
        rows += SettingsRow.Action(s(R.string.w_new_group), icon = R.drawable.w_ic_add) { CardMenu.newGroup(this) { screen.draw() } }
        return SettingsPage(GROUPS, s(R.string.w_p_groups), R.drawable.w_ic_folder, s(R.string.w_p_groups_desc), listOf(SettingsSection(null, rows)))
    }

    private fun rename(old: String) {
        val field = android.widget.EditText(this).apply { setText(old); setSingleLine(); setTextColor(ink) }
        val box = android.widget.FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        androidx.appcompat.app.AlertDialog.Builder(this).setTitle(R.string.w_rename).setView(box)
            .setPositiveButton(R.string.w_save) { _, _ ->
                val g = field.text.toString().trim().take(30)
                if (g.isEmpty() || g == old) return@setPositiveButton
                prefs.groups = prefs.groups.map { if (it == old) g else it }.let { if (g in it) it else it + g }.distinct()
                val store = WalletStore.get(this)
                store.all().filter { it.group == old && it.isMine }.forEach { store.put(it.copy(group = g)) }
                org.plentysoftware.connect.ConnectSync.soon(this)
                screen.draw()
            }
            .setNegativeButton(android.R.string.cancel, null).showPlenty(this)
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
            org.plentysoftware.connect.ConnectSync.soon(this)
            window.decorView.post { if (!isDestroyed) screen.draw() }
            return
        }
        org.plentysoftware.ui.PlentyDialogs.show(this, s(R.string.w_ids_phone_only), s(R.string.w_ids_phone_only_confirm),
            s(R.string.w_ids_phone_only_yes), {
                WalletStore.get(this).applyIdsPhoneOnly(true)
                org.plentysoftware.connect.ConnectSync.soon(this)
                screen.draw()
            }, s(android.R.string.cancel))
        // until it's answered, the switch shows off
        window.decorView.post { if (!isDestroyed) screen.draw() }
    }

    private val askNotifications = registerForActivityResult(androidx.activity.result.contract.ActivityResultContracts.RequestPermission()) { screen.draw() }

    private fun leadLabel(m: Int) = if (m % 60 == 0) resources.getQuantityString(R.plurals.w_hours_before, m / 60, m / 60) else getString(R.string.w_minutes_before, m)

    private fun notifySummary(): String = when {
        !WalletWork.canNotify(this) -> s(R.string.w_notifications_off)
        prefs.passReminders || prefs.expiryDays > 0 || prefs.giftReminders -> s(R.string.w_notifications_on)
        else -> s(R.string.w_notifications_none)
    }

    /** Notifications: what Wallet reminds you about, and Android's own settings for its notifications, on one page. */
    private fun reminders() = SettingsPage(REMINDERS, s(R.string.w_notifications), R.drawable.w_ic_bell, s(R.string.w_reminders_desc), listOf(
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
            SettingsRow.Choice(s(R.string.w_gift_low), s(R.string.w_gift_low_info),
                options = { listOf(5, 10, 20, 50).map { it to getString(R.string.w_gift_low_at, java.text.NumberFormat.getCurrencyInstance().apply { maximumFractionDigits = 0 }.format(it)) } },
                get = { prefs.giftLow }, set = { prefs.giftLow = it }, visible = { prefs.giftReminders }),
        )),
        SettingsSection(s(R.string.w_s_android), listOf(
            SettingsRow.Action(getString(org.fossify.commons.R.string.plenty_notifications_system), getString(org.fossify.commons.R.string.plenty_notifications_system_info),
                icon = R.drawable.w_ic_bell) { SharedPages.openNotificationSettings(it) },
        )),
    ))

    /**
     * Your data: the family's Move your data rows (with Export a selection opening Wallet's own picker, where you
     * tick the cards and choose the file), then the other apps and files Wallet works with.
     */
    private fun yourData(): SettingsPage {
        val base = SharedPages.yourData(this, listOf(
            SettingsSection(s(R.string.w_ie_apps), listOf(
                SettingsRow.Note(s(R.string.w_data_apps_note)),
                SettingsRow.Action(s(R.string.w_data_apps_row), s(R.string.w_data_apps_row_info), icon = R.drawable.w_ic_import) {
                    it.startActivity(Intent(it, ImportExportActivity::class.java))
                },
            )),
        ), DATA)
        val pickTitle = getString(org.fossify.commons.R.string.plenty_everything_export_some)
        val sections = base.sections.map { sec ->
            SettingsSection(sec.label, sec.rows.map { row ->
                if (row is SettingsRow.Action && row.title == pickTitle) {
                    SettingsRow.Action(row.title, s(R.string.w_export_pick_info), icon = row.icon) { a -> a.startActivity(Intent(a, ExportPickActivity::class.java)) }
                } else row
            })
        }
        return SettingsPage(base.id, base.title, base.icon, base.description, sections)
    }

    private fun needNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && !WalletWork.canNotify(this)) askNotifications.launch(android.Manifest.permission.POST_NOTIFICATIONS)
    }

    private fun updatesLabel(v: String) = s(when (v) { "off" -> R.string.w_updates_off; "wifi" -> R.string.w_updates_wifi; else -> R.string.w_updates_any })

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
                    runOnUiThread { toast(resources.getQuantityString(R.plurals.w_n_updated, n, n)) }
                }
            },
            SettingsRow.Note(s(R.string.w_updates_privacy)),
        )),
    ))

    private fun widget() = SettingsPage(WIDGET, s(R.string.w_p_widget), R.drawable.w_ic_widget, s(R.string.w_p_widget_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Note(s(R.string.w_widget_note)),
            SettingsRow.Action(s(R.string.w_widget_add)) { a ->
                val mgr = android.appwidget.AppWidgetManager.getInstance(a)
                if (mgr.isRequestPinAppWidgetSupported) mgr.requestPinAppWidget(android.content.ComponentName(a, WalletWidget::class.java), null, null)
                else a.toast(R.string.w_widget_by_hand)
            },
            SettingsRow.Note(s(R.string.w_shortcuts_note)),
            SettingsRow.Action(s(R.string.w_tile_add), s(R.string.w_tile_info)) { a -> addTile(a) },
        )),
    ))

    /** Quick Settings tile: Android 13 and later add it with one tap; before that it's added by hand. */
    private fun addTile(a: Activity) {
        if (Build.VERSION.SDK_INT >= 33) {
            try {
                val sbm = a.getSystemService(android.app.StatusBarManager::class.java)
                sbm.requestAddTileService(android.content.ComponentName(a, WalletTile::class.java), s(R.string.w_tile_label),
                    android.graphics.drawable.Icon.createWithResource(a, R.drawable.w_ic_tile), a.mainExecutor) { }
                return
            } catch (_: Exception) {
            }
        }
        org.plentysoftware.ui.PlentyDialogs.show(a, s(R.string.w_tile_add), s(R.string.w_tile_by_hand), s(android.R.string.ok), {})
    }

    private fun about() = SettingsPage(
        ABOUT, s(R.string.w_about), org.fossify.commons.R.drawable.plenty_ic_about, s(R.string.w_about_desc), listOf(
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.w_version), value = { BuildConfig.VERSION_NAME }) {},
                SettingsRow.Action(s(R.string.w_licence), value = { "GPL-3.0" }) { open(it, "$REPO/blob/main/LICENSE") },
                SettingsRow.Action(s(R.string.w_source), value = { REPO.removePrefix("https://") }) { open(it, REPO) },
            )),
            SettingsSection(null, listOf(
                SettingsRow.Action(s(R.string.w_support), s(R.string.w_support_info)) { open(it, "mailto:$SUPPORT?subject=" + Uri.encode("Plenty Wallet ${BuildConfig.VERSION_NAME}")) },
                SettingsRow.Action(s(R.string.w_report)) { open(it, "$REPO/issues/new") },
            )),
            SettingsSection(s(R.string.w_thanks), listOf(SettingsRow.Note(s(R.string.w_thanks_text)))),
            SettingsSection(null, listOf(SettingsRow.Note(s(R.string.w_privacy)))),
        )
    )

    private fun open(activity: Activity, url: String) {
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (_: Exception) {
        }
    }

    companion object {
        const val SHOWING = "showing"
        const val GROUPS = "groups"
        const val REMINDERS = "reminders"
        const val UPDATES = "updates"
        const val WIDGET = "widget"
        const val DATA = "wallet_data"
        const val ABOUT = "about"
        private const val REPO = "https://github.com/plentysoftware/plenty-wallet"
        private const val SUPPORT = "support@plentysoftware.org"
    }
}
