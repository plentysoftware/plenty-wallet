package org.plentysoftware.wallet

import android.content.Context
import android.content.Intent
import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.os.Bundle
import android.text.TextUtils
import android.text.util.Linkify
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.core.content.ContextCompat
import androidx.core.content.FileProvider
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyListItem
import org.plentysoftware.ui.PlentyMenu
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.list
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * One card, pass or ID, ready to show at the till or the gate: its barcode big on white with the screen at full
 * brightness, its photos, a pass's details, the balance, dates and notes.
 */
class CardActivity : WalletBaseActivity() {
    private val store by lazy { WalletStore.get(this) }
    private val prefs by lazy { WalletPrefs(this) }
    private val id by lazy { intent.getStringExtra(EXTRA_ID).orEmpty() }
    private lateinit var content: LinearLayout
    private var side = "barcode"
    private var unlocked = false
    private var pass: PkPass.Pass? = null
    private var passFile = ""
    private val changed = { runOnUiThread { if (!isDestroyed) draw() } }
    private var topInset = 0
    private var headerBox: View? = null
    private var askedOnOpen = false

    private fun padHeader(v: View) = v.setPadding(dp(8), topInset + dp(6), dp(8), dp(22))

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        content = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val scroll = ScrollView(this).apply { addView(content); isFillViewport = true }
        setContentView(scroll)
        // the status bar's height, kept: the header is made again on every change (a star, a sync), and a new view
        // doesn't get told it again, which left the buttons under the clock
        ViewCompat.setOnApplyWindowInsetsListener(scroll) { _, insets ->
            topInset = insets.getInsets(WindowInsetsCompat.Type.statusBars() or WindowInsetsCompat.Type.displayCutout()).top
            headerBox?.let { padHeader(it) }
            // the last buttons scroll clear of the gesture bar (and a tablet's taskbar)
            val nav = insets.getInsets(WindowInsetsCompat.Type.navigationBars() or WindowInsetsCompat.Type.displayCutout())
            content.setPadding(nav.left, 0, nav.right, nav.bottom)
            insets
        }
        store.onChange(changed)
        if (store.get(id) == null) {
            finish()
            return
        }
        store.used(id)
    }

    override fun onDestroy() {
        // leaving the card (Back, or the app closing) takes its prompt with it, never left over your wallet
        try { prompt?.cancelAuthentication() } catch (_: Exception) {}
        prompt = null
        store.removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        draw()
    }

    override fun onStop() {
        super.onStop()
        // an ID card locks again as soon as you leave it
        if (unlocked && !isChangingConfigurations) {
            unlocked = false
        }
    }

    private fun bright(on: Boolean) {
        window.attributes = window.attributes.apply {
            screenBrightness = if (on && prefs.brightness) WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_FULL else WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_NONE
        }
        if (on && prefs.keepScreenOn) window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON) else window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
    }

    private fun locked(i: WalletItem) = i.isId && prefs.lockIds && !unlocked

    private fun draw() {
        val i = store.get(id) ?: run { finish(); return }
        if (i.pass != passFile) {
            passFile = i.pass
            pass = try { store.file(i.pass)?.readBytes()?.let { PkPass.parse(it) } } catch (_: Exception) { null }
        }
        val colour = pass?.background ?: i.colour
        val fg = pass?.foreground?.takeIf { PlentyTheme.contrastRatio(it, colour) > 3 } ?: CardFace.on(colour)
        // an ID card stays out of screenshots, screen recordings and the recent-apps preview (which is taken as you
        // leave, while it's still unlocked); other cards follow Hide from screenshots
        if (i.isId || PlentyTheme.secureScreen(this)) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        else window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        window.setStatusBarAppearance(colour)
        window.setNavigationBarAppearance(page)
        content.setBackgroundColor(page)
        content.removeAllViews()
        content.addView(header(i, colour, fg))
        val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), 0, dp(16), dp(28)); clipChildren = false; clipToPadding = false }
        // the coloured header ends above the barcode's card, with a gap, like the top bar on every Plenty screen: it
        // used to run down behind the card and crowd the barcode and the card's picture
        content.addView(body, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(16) })
        if (locked(i)) {
            bright(false)
            body.addView(lockedPanel(i), lp())
            return
        }
        bright(side == "barcode" && i.hasBarcode)
        body.addView(codePanel(i), lp())
        pass?.let { p -> passDetails(body, p, colour, fg) }
        facts(body, i)
        if (i.note.isNotBlank()) {
            body.addView(panel(20).apply {
                setPadding(dp(16), dp(14), dp(16), dp(14))
                addView(text(getString(R.string.w_notes), 0.8f, muted))
                addView(text(i.note, 1f).apply { setPadding(0, dp(4), 0, 0); autoLinkMask = Linkify.WEB_URLS or Linkify.PHONE_NUMBERS or Linkify.EMAIL_ADDRESSES; setLinkTextColor(textAccent) })
            }, lp(top = dp(12)))
        }
        if (!i.isMine) body.addView(text(WalletShare.theirs(this, i), 0.85f, muted).apply { setPadding(dp(6), dp(14), dp(6), 0) })
        actions(body, i)
    }

    // ---------------------------------------------------------------- parts

    private fun header(i: WalletItem, colour: Int, fg: Int): View {
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = PlentyUi.rounded(this@CardActivity, colour, 28, top = false)
            setPadding(dp(8), 0, dp(8), dp(22))
        }
        headerBox = box
        padHeader(box)
        val bar = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        bar.addView(PlentyUi.iconButton(this, org.fossify.commons.R.drawable.ic_arrow_left_vector, getString(org.fossify.commons.R.string.back), fg) { finish() })
        bar.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f))
        bar.addView(PlentyUi.iconButton(this, if (i.starred) R.drawable.w_ic_star else R.drawable.w_ic_star_outline,
            getString(if (i.starred) R.string.w_unstar else R.string.w_star), fg) { store.put(i.copy(starred = !i.starred)); WalletSync.soon(this) })
        // a card shared with you to view only can't be changed; a locked ID card asks for your fingerprint first
        if (WalletShare.canEdit(this, i)) bar.addView(PlentyUi.iconButton(this, R.drawable.w_ic_edit, getString(R.string.w_edit), fg) {
            if (locked(i)) IdLock.ask(this, i) { unlocked = true; EditActivity.startEdit(this, i.id) } else EditActivity.startEdit(this, i.id)
        })
        bar.addView(PlentyUi.iconButton(this, org.fossify.commons.R.drawable.ic_three_dots_vector, getString(R.string.w_more), fg) { v -> CardMenu.show(this, i, unlocked = !locked(i), anchor = v) })
        box.addView(bar)
        val title = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(8), dp(10), 0) }
        title.addView(CardFace.tile(this, i.copy(colour = colour), 48))
        val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, 0, 0) }
        words.addView(text(i.name, 1.55f, fg, bold = true).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
        val sub = listOf(WalletStore.kindName(this, i), i.group).filter { it.isNotEmpty() }.distinct().joinToString(" · ")
        words.addView(text(sub, 0.88f, fg).apply { alpha = 0.85f })
        title.addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        box.addView(title)
        return box
    }

    /** The barcode (or the photos) on a white card, under the coloured header. */
    private fun codePanel(i: WalletItem): View {
        val white = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = PlentyUi.rounded(this@CardActivity, if (side == "barcode") 0xFFFFFFFF.toInt() else card, 26)
            elevation = dp(2).toFloat()
            setPadding(dp(18), dp(20), dp(18), dp(16))
        }
        val dark = 0xFF1F1A16.toInt()
        val sides = listOfNotNull("barcode", "front".takeIf { store.file(i.front) != null }, "back".takeIf { store.file(i.back) != null })
        if (side !in sides) side = "barcode"
        when (side) {
            "barcode" -> if (i.hasBarcode) {
                val img = ImageView(this).apply {
                    scaleType = ImageView.ScaleType.FIT_CENTER
                    contentDescription = getString(R.string.w_barcode_of, Barcodes.label(i.format), i.caption)
                }
                val square = Barcodes.isSquare(i.format)
                val w = resources.displayMetrics.widthPixels - dp(68)
                val h = when {
                    square -> minOf(w, dp(260))
                    i.format == "PDF_417" -> w / 3
                    else -> dp(120)
                }
                white.addView(img, LinearLayout.LayoutParams(if (square) h else ViewGroup.LayoutParams.MATCH_PARENT, h))
                ensureBackgroundThread {
                    val bmp = BarcodeImages.draw(i.number, i.format, if (square) h else w, h)
                    runOnUiThread {
                        if (bmp != null) {
                            img.setImageBitmap(bmp)
                            // smooth scaling would blur the bars
                            img.drawable?.isFilterBitmap = false
                        } else img.setImageDrawable(null)
                    }
                }
                white.addView(TextView(this).apply {
                    text = i.caption
                    setTextColor(dark)
                    textSize = if (i.caption.length > 24) 14f else 19f
                    typeface = Typeface.MONOSPACE
                    letterSpacing = if (i.caption.length > 24) 0f else 0.08f
                    gravity = Gravity.CENTER
                    setTextIsSelectable(true)
                    setPadding(0, dp(12), 0, 0)
                })
                if (prefs.brightness) {
                    val note = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) }
                    note.addView(icon(R.drawable.w_ic_sun, 0xFF6B5E55.toInt(), 16))
                    note.addView(TextView(this).apply { text = getString(R.string.w_bright); textSize = 12f; setTextColor(0xFF6B5E55.toInt()); setPadding(dp(6), 0, 0, 0) })
                    white.addView(note)
                }
            } else {
                // a card that's just a number
                white.addView(TextView(this).apply {
                    text = i.caption.ifEmpty { getString(R.string.w_no_number) }
                    setTextColor(dark)
                    textSize = 26f
                    typeface = Typeface.MONOSPACE
                    gravity = Gravity.CENTER
                    setTextIsSelectable(true)
                    setPadding(0, dp(16), 0, dp(16))
                })
            }
            else -> {
                val f = store.file(if (side == "front") i.front else i.back)
                val img = ImageView(this).apply {
                    adjustViewBounds = true
                    scaleType = ImageView.ScaleType.FIT_CENTER
                    contentDescription = getString(if (side == "front") R.string.w_front else R.string.w_back)
                    background = PlentyUi.rounded(this@CardActivity, card, 14)
                    clipToOutline = true
                    isClickable = true
                    setOnClickListener { f?.let { PhotoActivity.open(this@CardActivity, it.name) } }
                }
                white.addView(img, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
                ensureBackgroundThread {
                    val bmp = f?.readBytes()?.let { BarcodeImages.decodeFile(it) }
                    runOnUiThread { img.setImageBitmap(bmp) }
                }
            }
        }
        if (sides.size > 1) {
            val tabs = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                background = PlentyUi.rounded(this@CardActivity, PlentyTheme.mix(0xFFFFFFFF.toInt(), bar, 0.14f), 16)
                setPadding(dp(4), dp(4), dp(4), dp(4))
            }
            sides.forEach { s ->
                val on = s == side
                tabs.addView(TextView(this).apply {
                    text = getString(when (s) { "front" -> R.string.w_front; "back" -> R.string.w_back; else -> R.string.w_barcode })
                    textSize = 14f
                    setTypeface(typeface, if (on) Typeface.BOLD else Typeface.NORMAL)
                    setTextColor(if (on) dark else PlentyTheme.readableAccent(bar, 0xFFFFFFFF.toInt(), true))
                    background = if (on) PlentyUi.rounded(this@CardActivity, 0xFFFFFFFF.toInt(), 12) else null
                    gravity = Gravity.CENTER
                    minHeight = dp(48)
                    setPadding(dp(16), 0, dp(16), 0)
                    isClickable = true
                    isSelected = on
                    if (on) ViewCompat.setStateDescription(this, getString(org.fossify.commons.R.string.plenty_selected))
                    setOnClickListener { side = s; draw() }
                })
            }
            white.addView(tabs, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(14) })
        }
        return white
    }

    private fun lockedPanel(i: WalletItem): View = panel(26).apply {
        gravity = Gravity.CENTER_HORIZONTAL
        elevation = dp(4).toFloat()
        setPadding(dp(20), dp(26), dp(20), dp(20))
        addView(FrameLayout(this@CardActivity).apply {
            background = PlentyUi.rounded(this@CardActivity, soft, 36)
            addView(icon(R.drawable.w_ic_fingerprint, softInk, 38), FrameLayout.LayoutParams(dp(38), dp(38), Gravity.CENTER))
        }, LinearLayout.LayoutParams(dp(72), dp(72)))
        addView(text(getString(R.string.w_unlock_title), 1.2f, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(14), 0, dp(6)) })
        addView(text(getString(R.string.w_unlock_text), 0.92f, muted).apply { gravity = Gravity.CENTER })
        addView(button(getString(R.string.w_unlock), R.drawable.w_ic_lock, true) { unlock() }, lp(top = dp(18)))
        // the prompt itself comes up once the screen is showing (onWindowFocusChanged)
    }

    /**
     * A locked ID card asks for your fingerprint as soon as its screen is showing, once: cancelling the prompt leaves
     * you on this screen with Unlock, rather than the prompt popping straight back up. (Asking from the first drawing
     * was too early: the screen wasn't showing yet, so it often never asked at all.)
     */
    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        val i = store.get(id) ?: return
        if (hasFocus && !askedOnOpen && locked(i)) {
            askedOnOpen = true
            unlock()
        }
    }

    /** The fingerprint prompt showing for this card, put away if you leave the card while it's up. */
    private var prompt: BiometricPrompt? = null

    private fun unlock() {
        val i = store.get(id) ?: return
        prompt = IdLock.ask(this, i) {
            unlocked = true
            draw()
        }
    }

    /** A pass's own fields (gate, seat, boarding time...) and the details on its back. */
    private fun passDetails(body: LinearLayout, p: PkPass.Pass, colour: Int, fg: Int) {
        val fields = p.allFields
        if (fields.isNotEmpty()) {
            val grid = android.widget.GridLayout(this).apply { columnCount = 2; useDefaultMargins = false }
            fields.forEach { f ->
                grid.addView(LinearLayout(this).apply {
                    orientation = LinearLayout.VERTICAL
                    setPadding(dp(4), dp(6), dp(8), dp(6))
                    addView(text(f.label.ifEmpty { f.key }.uppercase(), 0.72f, muted))
                    addView(text(f.value, 1.05f, bold = true))
                }, android.widget.GridLayout.LayoutParams(android.widget.GridLayout.spec(android.widget.GridLayout.UNDEFINED), android.widget.GridLayout.spec(android.widget.GridLayout.UNDEFINED, 1f)).apply { width = 0 })
            }
            body.addView(panel(20).apply { setPadding(dp(12), dp(10), dp(12), dp(10)); addView(grid) }, lp(top = dp(12)))
        }
        if (p.voided) body.addView(text(getString(R.string.w_pass_voided), 0.95f, 0xFFC23A2E.toInt(), bold = true).apply { setPadding(dp(6), dp(12), 0, 0) })
        if (p.back.isNotEmpty()) {
            var open = false
            val details = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; visibility = View.GONE }
            p.back.forEach { f ->
                details.addView(text(f.label, 0.8f, muted).apply { setPadding(0, dp(10), 0, 0) })
                details.addView(text(f.value, 0.95f).apply { autoLinkMask = Linkify.WEB_URLS or Linkify.PHONE_NUMBERS or Linkify.EMAIL_ADDRESSES; setLinkTextColor(textAccent) })
            }
            val head = text(getString(R.string.w_pass_back), 1f, textAccent, bold = true).apply {
                isClickable = true
                minHeight = dp(48)
                gravity = Gravity.CENTER_VERTICAL
                setOnClickListener {
                    open = !open
                    details.visibility = if (open) View.VISIBLE else View.GONE
                }
            }
            body.addView(panel(20).apply { setPadding(dp(16), dp(4), dp(16), dp(12)); addView(head); addView(details) }, lp(top = dp(12)))
        }
    }

    /** Balance, dates, where: small tiles in a row. */
    private fun facts(body: LinearLayout, i: WalletItem) {
        val list = ArrayList<Pair<String, String>>()
        if (i.balance.isNotEmpty()) list.add(getString(R.string.w_balance) to CardFace.balanceText(i))
        i.whenAt?.let { list.add(getString(R.string.w_when) to CardFace.whenText(this, it)) }
        if (i.where.isNotEmpty() && pass == null) list.add(getString(R.string.w_where) to i.where)
        i.from?.let { list.add(getString(R.string.w_valid_from) to CardFace.date(this, it)) }
        i.expiry?.let { list.add(getString(if (it < System.currentTimeMillis()) R.string.w_expired else R.string.w_expires) to CardFace.date(this, it)) }
        if (list.isEmpty()) return
        val balanceLabel = getString(R.string.w_balance)
        val canChange = WalletShare.canEdit(this, i) && !i.isId
        list.chunked(2).forEach { two ->
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            two.forEachIndexed { n, (k, v) ->
                row.addView(panel(18).apply {
                    setPadding(dp(14), dp(12), dp(14), dp(12))
                    addView(text(k, 0.78f, muted))
                    addView(text(v, 1.05f, bold = true))
                    // tapping the balance changes it, like Update balance
                    if (k == balanceLabel && canChange) {
                        background = ripple(card, 18)
                        isClickable = true
                        contentDescription = "$k $v. " + getString(R.string.w_update_balance)
                        setOnClickListener { updateBalance(i) }
                    }
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (n == 1) marginStart = dp(10) })
            }
            if (two.size == 1) row.addView(View(this), LinearLayout.LayoutParams(0, 1, 1f).apply { marginStart = dp(10) })
            body.addView(row, lp(top = dp(12)))
        }
    }

    private fun actions(body: LinearLayout, i: WalletItem) {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        fun weight() = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (row.childCount > 0) marginStart = dp(10) }
        // an ID card is never shared with anyone, in any way
        if (!i.isId) row.addView(button(getString(R.string.w_share), R.drawable.w_ic_share, true) { CardMenu.share(this, i) }, weight())
        val joined = org.plentysoftware.connect.Connect.client(this).isJoined
        if (i.isMine && !i.isId) {
            row.addView(button(getString(if (i.shared) R.string.w_household_on else R.string.w_household_off), R.drawable.w_ic_people, false) {
                WalletShare.pick(this, i) { share, local ->
                    store.setPlace(i.id, share, local)
                    WalletSync.soon(this)
                }
            }, weight())
        } else if (pass?.canUpdate == true) {
            row.addView(button(getString(R.string.w_update_pass), R.drawable.w_ic_refresh, false) { updatePass(i) }, weight())
        }
        if (row.childCount > 0) body.addView(row, lp(top = dp(16)))
        if (pass?.canUpdate == true && i.isMine && !i.isId && joined) {
            body.addView(button(getString(R.string.w_update_pass), R.drawable.w_ic_refresh, false) { updatePass(i) }, lp(top = dp(10)))
        }
        // a gift card (or any card with a balance) you can change: what's left, or what you spent
        val more = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        if (WalletShare.canEdit(this, i) && !i.isId && (i.balance.isNotEmpty() || i.isMoney)) {
            more.addView(button(getString(R.string.w_update_balance), R.drawable.w_ic_coins, false) { updateBalance(i) }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        if (WalletCalendar.choices(i).isNotEmpty()) {
            // "Add to calendar" in full when it has the row to itself; "Calendar" beside Update balance
            val label = getString(if (more.childCount > 0) R.string.w_add_to_calendar_short else R.string.w_add_to_calendar)
            more.addView(button(label, R.drawable.w_ic_calendar, false) { WalletCalendar.add(this, i) },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (more.childCount > 0) marginStart = dp(10) })
        }
        if (more.childCount > 0) body.addView(more, lp(top = dp(10)))
    }

    private fun updateBalance(i: WalletItem) {
        BalanceDialog.show(this, i) { v ->
            val now = store.get(i.id) ?: return@show
            store.put(now.copy(balance = v, unit = now.unit.ifEmpty { if (i.isMoney) i.unit else "" }))
            WalletSync.soon(this)
        }
    }

    private fun updatePass(i: WalletItem) {
        toast(R.string.w_checking)
        ensureBackgroundThread {
            val r = try { PassUpdates.update(this, i) } catch (_: Exception) { PassUpdates.Outcome.CANT }
            runOnUiThread {
                toast(when (r) {
                    PassUpdates.Outcome.UPDATED -> R.string.w_pass_updated
                    PassUpdates.Outcome.SAME -> R.string.w_pass_same
                    PassUpdates.Outcome.CANT -> R.string.w_pass_cant_update
                })
                if (r == PassUpdates.Outcome.UPDATED) WalletSync.soon(this)
            }
        }
    }

    companion object {
        const val EXTRA_ID = "id"
        fun intent(context: Context, id: String) = Intent(context, CardActivity::class.java).putExtra(EXTRA_ID, id)
    }
}

/**
 * ID cards' lock: your fingerprint, face or the phone's PIN before an ID card's number, barcode or photos show, are
 * changed or leave the app. With no screen lock set on the phone there's nothing to check against, so it says so and
 * opens (the setting's page says this too).
 */
object IdLock {
    fun needed(context: Context, i: WalletItem) = i.isId && WalletPrefs(context).lockIds

    /**
     * Asks, then [go]es. Straight to [go] when the card isn't a locked ID card ([always]: any ID card, locked or not:
     * an ID card leaving the phone while they're kept on this phone only). Returns the prompt, if one showed.
     */
    fun ask(a: androidx.fragment.app.FragmentActivity, i: WalletItem, always: Boolean = false, go: () -> Unit): BiometricPrompt? {
        if (!needed(a, i) && !(always && i.isId)) {
            go()
            return null
        }
        val allowed = BiometricManager.Authenticators.BIOMETRIC_WEAK or BiometricManager.Authenticators.DEVICE_CREDENTIAL
        if (BiometricManager.from(a).canAuthenticate(allowed) != BiometricManager.BIOMETRIC_SUCCESS) {
            a.toast(R.string.w_no_screen_lock)
            go()
            return null
        }
        val prompt = BiometricPrompt(a, ContextCompat.getMainExecutor(a), object : BiometricPrompt.AuthenticationCallback() {
            override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                if (!a.isFinishing && !a.isDestroyed) go()
            }
        })
        try {
            prompt.authenticate(BiometricPrompt.PromptInfo.Builder()
                .setTitle(a.getString(R.string.w_unlock_title))
                .setSubtitle(i.name)
                .setAllowedAuthenticators(allowed)
                .build())
        } catch (_: Exception) {
            // the prompt can't show just now (the screen is going away): nothing opens
            return null
        }
        return prompt
    }
}

/** What you can do with a card: from its screen's ⋮, or a long press on it in your wallet. */
object CardMenu {
    /**
     * [unlocked]: an ID card already unlocked on its screen (its number can show without asking again). [anchor]: the
     * ⋮ button (the menu opens under it, in the family's menu card); without one (a long press) it opens as a list.
     */
    fun show(a: WalletBaseActivity, i: WalletItem, unlocked: Boolean = false, anchor: View? = null) {
        val store = WalletStore.get(a)
        val items = ArrayList<PlentyListItem>()
        // what shows an ID card's number asks first, unless it's open already
        fun guarded(go: () -> Unit): () -> Unit = { if (unlocked) go() else IdLock.ask(a, i, go = go) }
        fun add(label: Int, icon: Int, danger: Boolean = false, go: () -> Unit) { items += PlentyListItem(a.getString(label), icon = icon, danger = danger, onPick = go) }
        if (WalletShare.canEdit(a, i)) add(R.string.w_edit, R.drawable.w_ic_edit, go = guarded { EditActivity.startEdit(a, i.id) })
        add(if (i.starred) R.string.w_unstar else R.string.w_star, if (i.starred) R.drawable.w_ic_star else R.drawable.w_ic_star_outline) { store.put(i.copy(starred = !i.starred)); sync(a) }
        add(R.string.w_move_to_group, R.drawable.w_ic_folder) { pickGroup(a, i) }
        // an ID card is never shared, in any way
        if (!i.isId) add(R.string.w_share, R.drawable.w_ic_share) { share(a, i) }
        if (!i.isId) add(R.string.w_add_to_home, R.drawable.w_ic_widget) { if (!Shortcuts.pin(a, i)) a.toast(R.string.w_cant_pin) }
        if (WalletCalendar.choices(i).isNotEmpty()) add(R.string.w_add_to_calendar, R.drawable.w_ic_calendar) { WalletCalendar.add(a, i) }
        add(if (i.archived) R.string.w_unarchive else R.string.w_archive, org.fossify.commons.R.drawable.plenty_ic_archive) { store.put(i.copy(archived = !i.archived)); sync(a) }
        add(if (i.isMine) R.string.w_delete else R.string.w_remove_shared, R.drawable.w_ic_bin, danger = true) {
            PlentyDialogs.show(a, a.getString(R.string.w_delete_title, i.name), a.getString(if (i.isMine) R.string.w_delete_bin else R.string.w_remove_shared_text),
                a.getString(R.string.w_delete), {
                    store.delete(i.id)
                    sync(a)
                    if (a is CardActivity) a.finish()
                }, a.getString(android.R.string.cancel))
        }
        if (anchor != null && PlentyMenu.show(anchor, items) != null) return
        PlentyDialogs.list(a, i.name, null, items)
    }

    private fun sync(a: WalletBaseActivity) = WalletSync.soon(a)

    fun pickGroup(a: WalletBaseActivity, i: WalletItem) {
        val store = WalletStore.get(a)
        val groups = store.groups()
        val names = listOf(a.getString(R.string.w_no_group)) + groups + a.getString(R.string.w_new_group)
        val picked = if (i.group.isEmpty()) 0 else groups.indexOf(i.group).let { if (it < 0) -1 else it + 1 }
        PlentyDialogs.choose(a, a.getString(R.string.w_move_to_group), null, names.mapIndexed { n, name ->
            PlentyChoice(name, null, false, if (n == names.lastIndex) R.drawable.w_ic_add else null) {
                when (n) {
                    0 -> store.put(i.copy(group = ""))
                    names.lastIndex -> newGroup(a) { g -> store.put(i.copy(group = g)); sync(a) }
                    else -> store.put(i.copy(group = groups[n - 1]))
                }
                sync(a)
            }
        }, picked = picked)
    }

    fun newGroup(a: WalletBaseActivity, done: (String) -> Unit) {
        PlentyDialogs.ask(a, a.getString(R.string.w_new_group), a.getString(R.string.w_group_name), yes = a.getString(R.string.w_save)) { typed ->
            val g = typed.trim().take(30)
            if (g.isNotEmpty()) {
                val prefs = WalletPrefs(a)
                if (g !in prefs.groups) prefs.groups = prefs.groups + g
                done(g)
            }
        }
    }

    /**
     * Sharing a card with someone (never an ID card): straight to their phone with a QR code (the card, its photos
     * and pass; over Wi-Fi when it's too big for the code), or through another app: its pass file, a picture of its
     * barcode with the number, or just the words. Sharing with people on your Plenty Connect server is the card's
     * Sharing button.
     */
    fun share(a: WalletBaseActivity, i: WalletItem) {
        if (i.isId) return
        val store = WalletStore.get(a)
        val options = ArrayList<PlentyChoice>()
        options += PlentyChoice(a.getString(R.string.w_send_once), a.getString(R.string.w_send_once_info), false, R.drawable.w_ic_scan) { sendOnce(a, i) }
        store.file(i.pass)?.let { f ->
            options += PlentyChoice(a.getString(R.string.w_share_pass), null, false, R.drawable.w_ic_ticket) {
                val dir = java.io.File(a.cacheDir, "share").apply { mkdirs(); listFiles()?.forEach { it.delete() } }
                val copy = java.io.File(dir, safe(i.name) + ".pkpass")
                f.copyTo(copy, overwrite = true)
                send(a, copy, "application/vnd.apple.pkpass")
            }
        }
        if (i.hasBarcode) options += PlentyChoice(a.getString(R.string.w_share_picture), null, false, R.drawable.w_ic_photo) {
            ensureBackgroundThread {
                val square = Barcodes.isSquare(i.format)
                val code = BarcodeImages.draw(i.number, i.format, if (square) 600 else 1000, if (square) 600 else 360) ?: return@ensureBackgroundThread
                val pad = 60
                val out = android.graphics.Bitmap.createBitmap(code.width + pad * 2, code.height + pad * 2 + 120, android.graphics.Bitmap.Config.ARGB_8888)
                val c = android.graphics.Canvas(out)
                c.drawColor(android.graphics.Color.WHITE)
                c.drawBitmap(code, pad.toFloat(), pad.toFloat(), null)
                val p = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { textSize = 44f; textAlign = android.graphics.Paint.Align.CENTER; typeface = Typeface.MONOSPACE }
                c.drawText(i.caption.take(40), out.width / 2f, code.height + pad + 80f, p)
                val dir = java.io.File(a.cacheDir, "share").apply { mkdirs(); listFiles()?.forEach { it.delete() } }
                val f = java.io.File(dir, safe(i.name) + ".png")
                f.outputStream().use { out.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) }
                a.runOnUiThread { send(a, f, "image/png") }
            }
        }
        options += PlentyChoice(a.getString(R.string.w_share_text), null, false, R.drawable.w_ic_file) {
            val words = listOf(i.name, i.caption, i.note.takeIf { it.isNotBlank() }).filterNotNull().filter { it.isNotEmpty() }.joinToString("\n")
            a.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, words), a.getString(R.string.w_share)))
        }
        PlentyDialogs.choose(a, a.getString(R.string.w_share), null, options)
    }

    /** Send once: the card (photos and pass too) to someone nearby, as a QR code their Plenty Wallet scans. */
    private fun sendOnce(a: WalletBaseActivity, i: WalletItem) {
        a.toast(R.string.w_preparing)
        ensureBackgroundThread {
            val text = try { WalletData.sendText(a, i) } catch (_: Exception) { null }
            a.runOnUiThread {
                if (a.isDestroyed) return@runOnUiThread
                if (text == null) a.toast(R.string.w_cant_save)
                else org.plentysoftware.share.SendOnce(a, i.name, text, shareText = WalletData.plainText(i))
            }
        }
    }

    private fun safe(name: String) = name.replace(Regex("[\\\\/:*?\"<>|]"), "_").take(60).ifBlank { "Card" }

    private fun send(a: WalletBaseActivity, f: java.io.File, type: String) {
        val uri = FileProvider.getUriForFile(a, "${a.packageName}.provider", f)
        val send = Intent(Intent.ACTION_SEND).setType(type).putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        a.startActivity(Intent.createChooser(send, a.getString(R.string.w_share)))
    }
}

/** A card's photo, full screen. */
class PhotoActivity : WalletBaseActivity() {
    /** An ID card's photo stays out of screenshots and the recent-apps preview, like the card's own screen. */
    private var secure = false

    override fun onResume() {
        super.onResume()
        // the shared code sets the screenshot setting on every resume: an ID card's photo stays hidden whatever it is
        if (secure || PlentyTheme.secureScreen(this)) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val name = intent.getStringExtra("file").orEmpty()
        val f = WalletStore.get(this).file(name) ?: run { finish(); return }
        secure = WalletStore.get(this).all().any { it.isId && (it.front == name || it.back == name) }
        val img = ImageView(this).apply {
            scaleType = ImageView.ScaleType.FIT_CENTER
            setBackgroundColor(0xFF000000.toInt())
            contentDescription = getString(R.string.w_photo)
            setOnClickListener { finish() }
        }
        setContentView(img)
        if (secure) window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        window.setStatusBarAppearance(0xFF000000.toInt())
        window.setNavigationBarAppearance(0xFF000000.toInt())
        window.attributes = window.attributes.apply { screenBrightness = WindowManager.LayoutParams.BRIGHTNESS_OVERRIDE_FULL }
        ensureBackgroundThread {
            val b = BarcodeImages.decodeFile(f.readBytes())
            runOnUiThread { img.setImageBitmap(b) }
        }
    }

    companion object {
        fun open(context: Context, file: String) = context.startActivity(Intent(context, PhotoActivity::class.java).putExtra("file", file))
    }
}
