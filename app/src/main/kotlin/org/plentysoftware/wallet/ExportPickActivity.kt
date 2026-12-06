package org.plentysoftware.wallet

import android.content.res.ColorStateList
import android.os.Bundle
import android.text.InputType
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.RadioButton
import android.widget.ScrollView
import androidx.core.view.ViewCompat
import androidx.activity.result.contract.ActivityResultContracts
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.share.PlentyEverything
import org.plentysoftware.share.PlentyExport
import org.plentysoftware.share.PlentyProtect
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyAlertBuilder
import org.plentysoftware.ui.PlentyUi
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Export a selection, Wallet's way: first what kind of file (Plenty Wallet's own, or one another app reads), then
 * tick exactly which cards and passes go in, and for Plenty Wallet's file whether your settings and Plenty Connect
 * details go too. Cards that can't go in the chosen file are greyed, with the reason.
 */
class ExportPickActivity : WalletBaseActivity() {
    private val store by lazy { WalletStore.get(this) }
    private lateinit var body: LinearLayout
    private lateinit var go: View
    private var format = PLENTY
    private val chosen = LinkedHashSet<String>()
    private var withSettings = true
    private var withConnect = false
    private var pending: PlentyExport? = null

    private val save = registerForActivityResult(ActivityResultContracts.CreateDocument("application/octet-stream")) { uri ->
        val e = pending ?: return@registerForActivityResult
        pending = null
        if (uri == null) return@registerForActivityResult
        ensureBackgroundThread {
            val ok = try {
                contentResolver.openOutputStream(uri, "wt")?.use { e.writeTo(it) } != null
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                toast(if (ok) R.string.w_exported else R.string.w_cant_save)
                if (ok) finish()
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        format = savedInstanceState?.getString("format") ?: intent.getStringExtra(EXTRA_FORMAT) ?: PLENTY
        val mine = store.all().filter { it.isMine }
        // with Keep ID cards on this phone only, ID cards go in only when you tick them yourself
        savedInstanceState?.getStringArrayList("chosen")?.let { chosen.addAll(it) } ?: chosen.addAll(mine.filter { !idsOptIn(it) }.map { it.id })
        withSettings = savedInstanceState?.getBoolean("settings") ?: true
        withConnect = savedInstanceState?.getBoolean("connect") ?: false

        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val top = PlentyTopBar(this)
        top.setTitle(getString(R.string.w_export_pick_title))
        top.showBack { finish() }
        root.addView(top)
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(12), dp(16), dp(24)) }
        root.addView(ScrollView(this).apply { addView(body); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        val foot = FrameLayout(this).apply { setBackgroundColor(page); setPadding(dp(16), dp(10), dp(16), dp(14)) }
        root.addView(foot)
        setContentView(root)
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(foot) { v, insets ->
            val b = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars())
            v.setPadding(dp(16) + b.left, dp(10), dp(16) + b.right, dp(14) + b.bottom)
            insets
        }
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        go = button("", R.drawable.w_ic_export, true) { export() }
        foot.addView(go)
        draw()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString("format", format)
        outState.putStringArrayList("chosen", ArrayList(chosen))
        outState.putBoolean("settings", withSettings)
        outState.putBoolean("connect", withConnect)
    }

    private fun mine() = store.all().filter { it.isMine }

    /** An ID card that only goes in when ticked by hand (Keep ID cards on this phone only is on). */
    private fun idsOptIn(i: WalletItem) = i.isId && WalletPrefs(this).idsPhoneOnly

    /** Why [i] can't go in the chosen file, or null if it can. */
    private fun whyNot(i: WalletItem): String? = when (format) {
        CATIMA -> if (i.isPass) getString(R.string.w_why_not_catima) else null
        PKPASS -> if (store.file(i.pass) == null) getString(R.string.w_why_not_pkpass) else null
        else -> null
    }

    private fun picked() = mine().filter { it.id in chosen && whyNot(it) == null }

    private fun draw() {
        body.removeAllViews()
        body.addView(text(getString(R.string.w_export_pick_intro), 0.92f, muted).apply { setPadding(dp(4), 0, dp(4), 0) })

        // 1. the file
        body.addView(label(getString(R.string.w_export_as)))
        val files = panel().apply { clipToOutline = true }
        listOf(
            Triple(PLENTY, R.string.w_fmt_plenty, R.string.w_export_plenty_info),
            Triple(CATIMA, R.string.w_fmt_catima, R.string.w_export_catima_info),
            Triple(PKPASS, R.string.w_fmt_pkpass, R.string.w_export_pkpass_info),
            Triple(CSV, R.string.w_fmt_csv, R.string.w_export_csv_info),
        ).forEachIndexed { n, (id, name, info) ->
            if (n > 0) files.addView(divider())
            files.addView(choiceRow(getString(name), getString(info), id == format) { format = id; draw() })
        }
        body.addView(files)

        // 2. what goes in
        val all = mine()
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.BOTTOM }
        head.addView(label(getString(R.string.w_export_what)), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        // Select all leaves out ID cards kept on this phone only: each of those is ticked on its own
        val able = all.filter { whyNot(it) == null && !idsOptIn(it) }
        if (able.isNotEmpty()) {
            val allOn = able.all { it.id in chosen }
            head.addView(text(getString(if (allOn) R.string.w_select_none else R.string.w_select_all), 0.88f, textAccent, bold = true).apply {
                setPadding(dp(10), dp(10), dp(6), dp(8))
                minHeight = dp(48)
                gravity = Gravity.CENTER_VERTICAL
                isClickable = true
                isFocusable = true
                ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
                    override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                        super.onInitializeAccessibilityNodeInfo(host, info)
                        info.className = "android.widget.Button"
                    }
                })
                setOnClickListener {
                    if (allOn) chosen.removeAll(able.map { it.id }.toSet()) else chosen.addAll(able.map { it.id })
                    draw()
                }
            })
        }
        body.addView(head)
        if (all.isEmpty()) {
            body.addView(panel().apply {
                setPadding(dp(16), dp(14), dp(16), dp(14))
                addView(text(getString(R.string.w_nothing_to_export), 0.95f, muted))
            })
        } else {
            all.groupBy { it.group }.toSortedMap(compareBy<String> { it.isEmpty() }.thenBy { it.lowercase() }).forEach { (group, items) ->
                body.addView(text(group.ifEmpty { getString(R.string.w_no_group) }, 0.8f, muted, bold = true).apply { setPadding(dp(6), dp(10), 0, dp(6)) })
                val box = panel().apply { clipToOutline = true }
                items.sortedBy { it.name.lowercase() }.forEachIndexed { n, i ->
                    if (n > 0) box.addView(divider())
                    box.addView(cardRow(i))
                }
                body.addView(box)
            }
        }
        if (store.all().any { !it.isMine }) body.addView(text(getString(R.string.w_ie_also_share), 0.82f, muted).apply { setPadding(dp(6), dp(10), dp(6), 0) })

        // 3. the rest of Plenty Wallet's own file
        if (format == PLENTY) {
            body.addView(label(getString(R.string.w_export_also)))
            val extra = panel().apply { clipToOutline = true }
            extra.addView(checkRow(getString(R.string.w_export_settings), getString(R.string.w_export_settings_info), withSettings, true) { withSettings = it; draw() })
            extra.addView(divider())
            extra.addView(checkRow(getString(R.string.w_export_connect), getString(R.string.w_export_connect_info), withConnect, true) { withConnect = it; draw() })
            body.addView(extra)
        }

        // the button says what it'll do
        val n = picked().size
        val label = when {
            n == 0 && format == PLENTY && (withSettings || withConnect) -> getString(R.string.w_export_only_settings)
            n == 0 -> getString(R.string.w_export_none_ticked)
            else -> resources.getQuantityString(R.plurals.w_export_n, n, n)
        }
        val ready = n > 0 || (format == PLENTY && (withSettings || withConnect))
        (go as LinearLayout).let { b ->
            (b.getChildAt(b.childCount - 1) as android.widget.TextView).text = label
            b.contentDescription = label
            b.alpha = if (ready) 1f else 0.5f
            b.isEnabled = ready
        }
    }

    private fun divider() = View(this).apply {
        setBackgroundColor(PlentyTheme.mix(card, ink, 0.08f))
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1).apply { marginStart = dp(16); marginEnd = dp(16) }
    }

    private fun choiceRow(title: String, info: String, on: Boolean, onClick: () -> Unit) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(10), dp(10), dp(16), dp(10))
        minimumHeight = dp(56)
        background = ripple(card, 0)
        // the chosen one is already chosen: only the others can be tapped
        if (!on) setOnClickListener { onClick() }
        isClickable = !on
        addView(RadioButton(this@ExportPickActivity).apply {
            isChecked = on
            isClickable = false
            isFocusable = false
            buttonTintList = ColorStateList.valueOf(accent)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        })
        val words = LinearLayout(this@ExportPickActivity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(6), 0, 0, 0) }
        words.addView(text(title, 1f, bold = on))
        words.addView(text(info, 0.82f, muted))
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        contentDescription = "$title. $info"
        androidx.core.view.ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = "android.widget.RadioButton"
                info.isCheckable = true
                info.isChecked = on
            }
        })
    }

    private fun checkRow(title: String, info: String?, on: Boolean, enabled: Boolean, onChange: (Boolean) -> Unit) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(10), dp(8), dp(16), dp(8))
        minimumHeight = dp(56)
        isClickable = enabled
        alpha = if (enabled) 1f else 0.5f
        background = ripple(card, 0)
        setOnClickListener { if (enabled) onChange(!on) }
        addView(CheckBox(this@ExportPickActivity).apply {
            isChecked = on && enabled
            isClickable = false
            isFocusable = false
            buttonTintList = ColorStateList.valueOf(accent)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        })
        val words = LinearLayout(this@ExportPickActivity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(6), 0, 0, 0) }
        words.addView(text(title, 1f).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
        if (!info.isNullOrEmpty()) words.addView(text(info, 0.82f, muted))
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        contentDescription = listOfNotNull(title, info).joinToString(". ")
        androidx.core.view.ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: androidx.core.view.accessibility.AccessibilityNodeInfoCompat) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = "android.widget.CheckBox"
                info.isCheckable = true
                info.isChecked = on && enabled
                info.isEnabled = enabled
            }
        })
    }

    private fun cardRow(i: WalletItem): View {
        val why = whyNot(i)
        val sub = listOfNotNull(WalletStore.kindName(this, i), why, if (why == null && idsOptIn(i)) getString(R.string.w_export_id_opt_in) else null).joinToString(" · ")
        return checkRow(i.name, sub, i.id in chosen, why == null) { on -> if (on) chosen.add(i.id) else chosen.remove(i.id); draw() }
    }

    private fun stamp() = SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())

    private fun export() {
        val items = picked()
        if (items.isEmpty() && !(format == PLENTY && (withSettings || withConnect))) return
        // an ID card leaving the app asks for your fingerprint first, like showing it does (always, when ID cards are
        // kept on this phone only)
        val id = items.firstOrNull { IdLock.needed(this, it) || idsOptIn(it) }
        val go = { warnUnlocked { write(items) } }
        if (id != null) IdLock.ask(this, id, always = true, go = go) else go()
    }

    /**
     * Another app's file (Catima's, a pass, a spreadsheet) can't be locked with your backup password: when one is set,
     * it says so before the file is made, so nothing leaves unlocked without you knowing.
     */
    private fun warnUnlocked(go: () -> Unit) {
        if (format == PLENTY || !org.plentysoftware.share.PlentyBackupLock.isSet(this)) return go()
        org.plentysoftware.ui.PlentyDialogs.show(this, getString(R.string.w_export_unlocked_title), getString(R.string.w_export_unlocked_text),
            getString(R.string.w_export), go, getString(android.R.string.cancel))
    }

    private fun write(items: List<WalletItem>) {
        when (format) {
            CATIMA -> catima(items)
            PKPASS -> make(if (items.size == 1) items[0].name.replace(Regex("[\\\\/:*?\"<>|]"), "_").take(60) + ".pkpass" else "passes-${stamp()}.pkpasses") {
                if (items.size == 1) store.file(items[0].pass)!!.readBytes()
                else PkPass.zip(items.mapIndexed { n, i -> "${n + 1}.pkpass" to store.file(i.pass)!!.readBytes() }.toMap())
            }
            CSV -> make("plenty-wallet-${stamp()}.csv") { CardCsv.write(items) }
            else -> plenty(items)
        }
    }

    /** Plenty Wallet's own file: the same as Export everything, with just what you ticked (it can be locked). */
    private fun plenty(items: List<WalletItem>) {
        val parts = LinkedHashSet<String>()
        if (items.isNotEmpty()) parts += PlentyEverything.DATA
        if (withSettings) parts += PlentyEverything.SETTINGS
        if (withConnect) parts += PlentyEverything.CONNECT
        toast(R.string.w_preparing)
        val ids = items.map { it.id }.toSet()
        ensureBackgroundThread {
            val e = try {
                synchronized(WalletData) {
                    WalletData.only = ids
                    try { PlentyEverything.export(this, parts) } finally { WalletData.only = null }
                }
            } catch (_: Exception) {
                null
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                if (e == null) return@runOnUiThread toast(R.string.w_cant_save)
                PlentyProtect.askExport(this, e) { out ->
                    pending = out
                    save.launch(out.fileName)
                }
            }
        }
    }

    private fun catima(cards: List<WalletItem>) {
        val field = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            hint = getString(R.string.w_password_optional)
            contentDescription = getString(R.string.w_password_optional)
            setTextColor(ink)
            PlentyUi.readableHint(this)
            isSingleLine = true
            minHeight = dp(48)
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
        }
        val box = FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        PlentyAlertBuilder(this).setTitle(R.string.w_fmt_catima).setMessage(R.string.w_catima_password_text).setView(box)
            .setPositiveButton(R.string.w_export) { _, _ ->
                val pw = field.text.toString().takeIf { it.isNotEmpty() }?.toCharArray()
                make("catima-${stamp()}.zip") { CatimaFormat.write(WalletData.outgoing(this, cards), pw) }
            }
            .setNegativeButton(android.R.string.cancel, null).show()
    }

    private fun make(name: String, build: () -> ByteArray) {
        toast(R.string.w_preparing)
        ensureBackgroundThread {
            val bytes = try { build() } catch (_: Exception) { null }
            runOnUiThread {
                if (bytes == null) toast(R.string.w_cant_save) else {
                    pending = PlentyExport(name, "application/octet-stream", bytes)
                    save.launch(name)
                }
            }
        }
    }

    companion object {
        const val EXTRA_FORMAT = "format"
        const val PLENTY = "plenty"
        const val CATIMA = "catima"
        const val PKPASS = "pkpass"
        const val CSV = "csv"
    }
}
