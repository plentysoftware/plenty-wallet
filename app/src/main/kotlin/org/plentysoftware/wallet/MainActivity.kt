package org.plentysoftware.wallet

import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.net.Uri
import android.os.Bundle
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import com.google.android.material.bottomsheet.BottomSheetDialog
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * Your wallet: passes coming up first, then your cards in a stack like a real wallet (or a plain list), with groups
 * to filter by, search, and Add.
 */
class MainActivity : WalletBaseActivity() {
    private val store by lazy { WalletStore.get(this) }
    private val prefs by lazy { WalletPrefs(this) }
    private lateinit var top: PlentyTopBar
    private lateinit var list: LinearLayout
    private lateinit var fab: LinearLayout
    private var query = ""
    private val changed = { runOnUiThread { if (!isDestroyed) draw() } }

    /** The next scan is a gift card's (it then asks how much is on it). */
    private var giftNext = false
    private val scan = registerForActivityResult(ScanContract()) { r ->
        val gift = giftNext
        giftNext = false
        val text = r.contents ?: return@registerForActivityResult
        EditActivity.startNew(this, number = text, format = Barcodes.normalise(r.formatName ?: ""), gift = gift)
    }
    private val pickPicture = registerForActivityResult(ActivityResultContracts.GetContent()) { uri -> uri?.let { fromPicture(it) } }
    private val pickFile = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { ReceiveActivity.handle(this, it, null) } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = FrameLayout(this)
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        top.setTitle(getString(R.string.w_wallet))
        // sort, then the settings cog at the far right, like every Plenty app
        top.addAction(org.fossify.commons.R.drawable.plenty_ic_sort, getString(R.string.w_sort_change)) { sortPicker() }
        top.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.w_settings)) {
            startActivity(Intent(this, WalletSettingsActivity::class.java))
        }
        top.enableSearch(getString(R.string.w_search)) {
            query = it
            draw()
        }
        column.addView(top)
        list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(10), dp(16), dp(110)) }
        column.addView(ScrollView(this).apply { addView(list); isFillViewport = true }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        root.addView(column)
        fab = addButton()
        root.addView(fab, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(56), Gravity.BOTTOM or Gravity.END).apply { setMargins(0, 0, dp(20), dp(24)) })
        PlentyUi.placeFab(fab, null)
        setContentView(root)
        // the Add button and the end of the list clear the gesture bar, or a tablet's taskbar (much taller), and
        // the navigation buttons on the side when the phone is turned sideways
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(root) { _, insets ->
            val bars = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.systemBars() or androidx.core.view.WindowInsetsCompat.Type.displayCutout())
            (fab.layoutParams as? FrameLayout.LayoutParams)?.let { lp ->
                lp.bottomMargin = dp(24) + bars.bottom
                lp.rightMargin = dp(20) + bars.right
                fab.layoutParams = lp
            }
            list.setPadding(dp(16) + bars.left, dp(10), dp(16) + bars.right, dp(110) + bars.bottom)
            insets
        }
        store.onChange(changed)
        org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
        if (intent?.getBooleanExtra(EXTRA_ADD, false) == true) addSheet()
    }

    override fun onDestroy() {
        store.removeListener(changed)
        super.onDestroy()
    }

    override fun onResume() {
        super.onResume()
        top.colour()
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        (list.parent as View).setBackgroundColor(page)
        paintFab()
        draw()
        WalletSync.maybeSync(this)
        org.plentysoftware.connect.ConnectSync.schedule(this)
        ensureBackgroundThread { Shortcuts.update(this) }
    }

    private fun addButton(): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(18), 0, dp(22), 0)
        elevation = dp(6).toFloat()
        isClickable = true
        contentDescription = getString(R.string.w_add)
        setOnClickListener { addSheet() }
        addView(ImageView(this@MainActivity).apply { setImageResource(R.drawable.w_ic_add) }, LinearLayout.LayoutParams(dp(24), dp(24)).apply { marginEnd = dp(8) })
        addView(TextView(this@MainActivity).apply { text = getString(R.string.w_add); textSize = 16f; setTypeface(typeface, Typeface.BOLD) })
    }

    private fun paintFab() {
        val bg = accent
        val fg = PlentyTheme.onColor(bg)
        fab.background = ripple(bg, 20)
        (fab.getChildAt(0) as ImageView).imageTintList = ColorStateList.valueOf(fg)
        (fab.getChildAt(1) as TextView).setTextColor(fg)
    }

    // ---------------------------------------------------------------- the list

    private fun matches(i: WalletItem): Boolean {
        val q = query.trim()
        return q.isEmpty() || i.name.contains(q, true) || i.note.contains(q, true) || i.group.contains(q, true) || i.where.contains(q, true) ||
            (!i.isId && i.caption.contains(q, true))
    }

    private fun sorted(items: List<WalletItem>) = when (prefs.sort) {
        "name" -> items.sortedWith(compareByDescending<WalletItem> { it.starred }.thenBy { it.name.lowercase() })
        "added" -> items.sortedWith(compareByDescending<WalletItem> { it.starred }.thenByDescending { it.made })
        else -> items
    }

    private fun draw() {
        list.removeAllViews()
        val all = store.all()
        val groups = all.filter { !it.archived }.map { it.group }.filter { it.isNotEmpty() }.distinct()
        // a group that's gone (or no archived cards left): back to All
        prefs.filter.let { f -> if ((f.isNotEmpty() && f != ARCHIVED && f !in groups) || (f == ARCHIVED && all.none { it.archived })) prefs.filter = "" }
        val filter = prefs.filter
        val archivedView = filter == ARCHIVED
        // group chips, inside the top bar under the search like every Plenty app: All, your groups, then Archived
        if (groups.isNotEmpty() || all.any { it.archived }) {
            val chips = ArrayList<Pair<String, String>>()
            chips.add("" to getString(R.string.w_all))
            groups.forEach { chips.add(it to it) }
            if (all.any { it.archived }) chips.add(ARCHIVED to getString(R.string.w_archived))
            top.setChips(chips, prefs.filter) { prefs.filter = it; draw() }
        } else {
            top.slot.removeAllViews()
            top.slot.setPadding(0, 0, 0, 0)
        }
        val shown = sorted(all.filter { matches(it) && (if (archivedView) it.archived else !it.archived) && (filter.isEmpty() || archivedView || it.group == filter) })

        // an empty wallet offers one add button (the empty screen's), not two (standard §5)
        fab.visibility = if (all.isEmpty()) View.GONE else View.VISIBLE
        if (all.isEmpty()) {
            empty()
            return
        }
        if (shown.isEmpty()) {
            list.addView(text(getString(R.string.w_none_match), 1f, muted).apply { gravity = Gravity.CENTER; setPadding(0, dp(48), 0, 0) })
            return
        }
        // passes coming up: from six hours ago to two days ahead
        val now = System.currentTimeMillis()
        val soon = if (archivedView) emptyList() else shown.filter { it.whenAt != null && it.whenAt > now - 6 * 3600_000L && it.whenAt < now + 2 * 86_400_000L }
            .sortedBy { it.whenAt }
        if (soon.isNotEmpty()) {
            list.addView(label(getString(R.string.w_coming_up)))
            soon.forEach { list.addView(upcoming(it), lp(top = dp(8))) }
        }
        val rest = shown - soon.toSet()
        if (rest.isEmpty()) return
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.BOTTOM }
        head.addView(label(getString(if (archivedView) R.string.w_archived else R.string.w_cards)), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        head.addView(text(getString(when (prefs.sort) { "name" -> R.string.w_sort_name; "added" -> R.string.w_sort_added; else -> R.string.w_sort_used }), 0.82f, muted).apply {
            setPadding(dp(8), 0, dp(4), dp(8))
            minHeight = dp(48)
            gravity = Gravity.BOTTOM
            isClickable = true
            contentDescription = getString(R.string.w_sort_change) + ". " + text
            setOnClickListener { sortPicker() }
        })
        list.addView(head)
        if (prefs.look == "list" || query.isNotBlank()) rest.forEach { list.addView(row(it), lp(top = dp(8))) } else stack(rest)
        org.plentysoftware.bin.PlentyBin.tellIfPending(this)
    }

    private fun empty() {
        list.addView(LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(24), dp(56), dp(24), dp(24))
            addView(ImageView(this@MainActivity).apply {
                setImageResource(R.drawable.w_ic_wallet)
                imageTintList = ColorStateList.valueOf(softInk)
                background = PlentyUi.rounded(this@MainActivity, soft, 24)
                scaleType = ImageView.ScaleType.CENTER
            }, LinearLayout.LayoutParams(dp(76), dp(76)))
            addView(text(getString(R.string.w_empty_title), 1.15f, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(16), 0, dp(6)) })
            addView(text(getString(R.string.w_empty_hint), 0.92f, muted).apply { gravity = Gravity.CENTER })
            addView(button(getString(R.string.w_add_first), R.drawable.w_ic_add, true) { addSheet() }, lp(top = dp(20)))
            addView(button(getString(R.string.w_bring_in), R.drawable.w_ic_import, false) { startActivity(Intent(this@MainActivity, ImportExportActivity::class.java)) }, lp(top = dp(10)))
        })
    }

    /** A pass coming up: a wide strip in the pass's colour. */
    private fun upcoming(i: WalletItem): View {
        val fg = CardFace.on(i.colour)
        return LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            background = ripple(i.colour, 22)
            setPadding(dp(14), dp(14), dp(14), dp(14))
            isClickable = true
            contentDescription = "${i.name}, ${CardFace.whenText(this@MainActivity, i.whenAt!!)}"
            setOnClickListener { open(i) }
            addView(CardFace.tile(this@MainActivity, i, 44))
            val words = LinearLayout(this@MainActivity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
            words.addView(text(i.name, 1f, fg, bold = true).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END })
            words.addView(text(listOf(CardFace.whenText(this@MainActivity, i.whenAt!!), i.where).filter { it.isNotBlank() }.joinToString(" · "), 0.85f, fg).apply { alpha = 0.88f; maxLines = 2 })
            addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
    }

    private val cardHeight get() = dp(196)
    private val peek get() = dp(62)

    /** The cards overlapping like in a wallet: each shows its top strip, the last one shows whole. */
    private fun stack(items: List<WalletItem>) {
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; clipChildren = false; clipToPadding = false; setPadding(0, dp(4), 0, 0) }
        items.forEachIndexed { n, i ->
            val last = n == items.lastIndex
            val face = face(i, last)
            face.elevation = dp(2 + minOf(n, 12)).toFloat()
            box.addView(face, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, cardHeight).apply { if (n > 0) topMargin = peek - cardHeight })
        }
        list.addView(box)
    }

    /** A card's face. The front-most one also shows its barcode, ready at the till. */
    private fun face(i: WalletItem, whole: Boolean): View {
        val fg = CardFace.on(i.colour)
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = ripple(i.colour, 22)
            setPadding(dp(16), dp(14), dp(16), dp(14))
            isClickable = true
            contentDescription = "${i.name}, ${CardFace.subtitle(this@MainActivity, i)}"
            setOnClickListener { open(i) }
            setOnLongClickListener { CardMenu.show(this@MainActivity, i); true }
        }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(CardFace.tile(this, i, 34))
        head.addView(text(i.name, 1.05f, fg, bold = true).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END; setPadding(dp(10), 0, dp(8), 0) },
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        if (i.starred) head.addView(icon(R.drawable.w_ic_star, fg, 18), LinearLayout.LayoutParams(dp(18), dp(18)).apply { marginEnd = dp(6) })
        if (!i.isMine || i.shared) head.addView(icon(R.drawable.w_ic_people, fg, 18, getString(if (i.isMine) R.string.w_shared_by_you else R.string.w_shared_with_you)),
            LinearLayout.LayoutParams(dp(18), dp(18)).apply { marginEnd = dp(6) })
        head.addView(text(CardFace.subtitle(this, i), 0.8f, fg).apply { alpha = 0.88f; maxLines = 1 })
        box.addView(head)
        if (whole && !i.isId && !i.hasBarcode && i.caption.isNotEmpty()) {
            // a card that's just a number: the number, big, where the barcode would be (not an empty coloured card)
            box.addView(TextView(this).apply {
                text = i.caption
                setTextColor(0xFF1F1A16.toInt())
                textSize = 22f
                typeface = Typeface.MONOSPACE
                gravity = Gravity.CENTER
                maxLines = 2
                ellipsize = TextUtils.TruncateAt.END
                background = PlentyUi.rounded(this@MainActivity, 0xFFFFFFFF.toInt(), 14)
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f).apply { topMargin = dp(12) })
        }
        if (whole && !i.isId && i.hasBarcode) {
            val white = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                background = PlentyUi.rounded(this@MainActivity, 0xFFFFFFFF.toInt(), 14)
                setPadding(dp(10), dp(8), dp(10), dp(6))
            }
            val img = ImageView(this).apply { scaleType = ImageView.ScaleType.FIT_CENTER; importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
            white.addView(img, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
            white.addView(TextView(this).apply {
                text = i.caption
                setTextColor(0xFF1F1A16.toInt())
                textSize = 12f
                typeface = Typeface.MONOSPACE
                gravity = Gravity.CENTER
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.MIDDLE
            })
            box.addView(white, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f).apply { topMargin = dp(12) })
            ensureBackgroundThread {
                val square = Barcodes.isSquare(i.format)
                val bmp = BarcodeImages.draw(i.number, i.format, if (square) 240 else 600, if (square) 240 else 160)
                runOnUiThread { if (bmp != null) img.setImageBitmap(bmp) }
            }
        }
        return box
    }

    /** A plain row (the list look, and search results). */
    private fun row(i: WalletItem): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        background = ripple(card, 20)
        setPadding(dp(12), dp(12), dp(14), dp(12))
        isClickable = true
        contentDescription = "${i.name}, ${CardFace.subtitle(this@MainActivity, i)}"
        setOnClickListener { open(i) }
        setOnLongClickListener { CardMenu.show(this@MainActivity, i); true }
        val tile = FrameLayout(this@MainActivity).apply { background = PlentyUi.rounded(this@MainActivity, i.colour, 12) }
        tile.addView(CardFace.tile(this@MainActivity, i, 40))
        addView(tile, LinearLayout.LayoutParams(dp(40), dp(40)))
        val words = LinearLayout(this@MainActivity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
        words.addView(text(i.name, 1f, bold = true).apply { maxLines = 1; ellipsize = TextUtils.TruncateAt.END })
        words.addView(text(CardFace.subtitle(this@MainActivity, i), 0.82f, muted).apply { maxLines = 1 })
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        if (i.starred) addView(icon(R.drawable.w_ic_star, textAccent, 20, getString(R.string.w_starred)))
    }

    private fun open(i: WalletItem) = startActivity(CardActivity.intent(this, i.id))

    /** Sort: the shared picker, a tick on the one in use. */
    private fun sortPicker() {
        val sorts = listOf("used" to R.string.w_sort_used, "name" to R.string.w_sort_name, "added" to R.string.w_sort_added)
        org.plentysoftware.ui.PlentyDialogs.choose(this, getString(R.string.w_sort), null, sorts.map { (key, name) ->
            org.plentysoftware.ui.PlentyChoice(getString(name)) { prefs.sort = key; draw() }
        }, picked = sorts.indexOfFirst { it.first == prefs.sort })
    }

    // ---------------------------------------------------------------- adding

    private fun addSheet() {
        val sheet = BottomSheetDialog(this)
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(8), dp(16), dp(24))
            background = PlentyUi.rounded(this@MainActivity, page, 28, bottom = false)
        }
        box.addView(View(this).apply { background = PlentyUi.rounded(this@MainActivity, muted, 2) }, LinearLayout.LayoutParams(dp(40), dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(12) })
        box.addView(text(getString(R.string.w_add_title), 1.4f, bold = true).apply { setPadding(dp(4), 0, 0, 0) })
        fun option(iconRes: Int, title: Int, sub: Int, go: () -> Unit) = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(14), dp(11), dp(14), dp(11))
            background = ripple(card, 0)
            isClickable = true
            setOnClickListener { sheet.dismiss(); go() }
            addView(FrameLayout(this@MainActivity).apply {
                // the same accent tiles as the settings rows
                background = PlentyUi.rounded(this@MainActivity, accent, 11)
                addView(icon(iconRes, PlentyTheme.onColor(accent), 20), FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
            }, LinearLayout.LayoutParams(dp(38), dp(38)))
            val words = LinearLayout(this@MainActivity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), 0, 0, 0) }
            words.addView(text(getString(title), 1f))
            words.addView(text(getString(sub), 0.8f, muted))
            addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        fun group(name: Int, vararg rows: View) {
            box.addView(label(getString(name)))
            val p = panel().apply { clipToOutline = true }
            rows.forEachIndexed { n, r ->
                p.addView(r)
                if (n < rows.lastIndex) p.addView(View(this).apply { setBackgroundColor(PlentyTheme.mix(card, ink, 0.08f)) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1))
            }
            box.addView(p)
        }
        group(R.string.w_from_the_card,
            option(R.drawable.w_ic_scan, R.string.w_add_scan, R.string.w_add_scan_info) { startScan() },
            option(R.drawable.w_ic_photo, R.string.w_add_photo, R.string.w_add_photo_info) { pickPicture.launch("image/*") },
            option(R.drawable.w_ic_keyboard, R.string.w_add_type, R.string.w_add_type_info) { EditActivity.startNew(this) },
            option(R.drawable.w_ic_gift, R.string.w_add_gift, R.string.w_add_gift_info) { giftNext = true; startScan() },
            option(R.drawable.w_ic_id, R.string.w_add_id, R.string.w_add_id_info) { EditActivity.startNew(this, kind = WalletItem.ID) },
        )
        group(R.string.w_from_a_file,
            option(R.drawable.w_ic_ticket, R.string.w_add_pass, R.string.w_add_pass_info) { pickFile.launch(arrayOf("*/*")) },
            option(R.drawable.w_ic_file, R.string.w_add_pdf, R.string.w_add_pdf_info) { pickFile.launch(arrayOf("application/pdf")) },
            option(R.drawable.w_ic_import, R.string.w_add_other_app, R.string.w_add_other_app_info) { startActivity(Intent(this, ImportExportActivity::class.java)) },
        )
        box.addView(text(getString(R.string.w_add_share_hint), 0.8f, muted).apply { setPadding(dp(6), dp(12), dp(6), 0) })
        sheet.setContentView(ScrollView(this).apply { addView(box) })
        sheet.window?.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)?.setBackgroundColor(android.graphics.Color.TRANSPARENT)
        sheet.show()
    }

    private fun startScan() {
        scan.launch(ScanOptions()
            .setPrompt(getString(R.string.w_scan_prompt))
            .setBeepEnabled(false)
            .setOrientationLocked(false))
    }

    private fun fromPicture(uri: Uri) {
        toast(R.string.w_looking)
        ensureBackgroundThread {
            val found = try {
                val (bytes, _, _) = WalletImport.readUri(this, uri)
                BarcodeImages.barcodesInPicture(bytes)
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread { if (!isDestroyed) ReceiveActivity.pictureCodes(this, found) {} }
        }
    }

    companion object {
        const val ARCHIVED = "\u0000archived"
        const val EXTRA_ADD = "add"
    }
}
