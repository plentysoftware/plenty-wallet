package org.plentysoftware.wallet

import android.app.Activity
import android.app.DatePickerDialog
import android.app.TimePickerDialog
import android.content.Intent
import android.content.res.ColorStateList
import android.net.Uri
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.PlentyAlertBuilder
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.util.Calendar

/** Making a card, or changing one: what it is, its number and barcode, colour, group, dates, photos and notes. */
class EditActivity : WalletBaseActivity() {
    private val store by lazy { WalletStore.get(this) }
    private lateinit var item: WalletItem
    private var isNew = true
    private lateinit var form: LinearLayout
    private lateinit var preview: ImageView
    private lateinit var previewText: android.widget.TextView
    private var autoFormat = true
    /** New photos waiting for Save ("" means take the photo off). */
    private val newPhotos = HashMap<String, ByteArray?>()
    private var photoTarget = "front"
    private var cameraFile: File? = null

    private val scan = registerForActivityResult(ScanContract()) { r ->
        val text = r.contents ?: return@registerForActivityResult
        item = item.copy(number = text, format = Barcodes.normalise(r.formatName ?: "").takeIf { it != WalletItem.NO_BARCODE } ?: Barcodes.guess(text))
        autoFormat = false
        build()
    }
    private val takePhoto = registerForActivityResult(ActivityResultContracts.TakePicture()) { ok ->
        val f = cameraFile
        if (ok && f != null && f.exists()) gotPhoto(f.readBytes())
    }
    private val askCamera = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok -> if (ok) launchCamera() else toast(R.string.w_no_camera) }
    private val pickPhoto = registerForActivityResult(ActivityResultContracts.GetContent()) { uri: Uri? ->
        uri?.let { u ->
            ensureBackgroundThread {
                // a picture of any size can be picked: read no more than a photo needs (a huge file can't run the
                // phone out of memory)
                val bytes = try {
                    contentResolver.openInputStream(u)?.use { org.plentysoftware.share.PlentyFiles.readLimited(it, MAX_PHOTO) }
                } catch (_: Exception) {
                    null
                }
                runOnUiThread { if (bytes != null) gotPhoto(bytes) else toast(R.string.w_cant_open) }
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val id = intent.getStringExtra(EXTRA_ID)
        val existing = id?.let { store.get(it) }
        isNew = existing == null
        item = existing ?: WalletItem(
            kind = intent.getStringExtra(EXTRA_KIND) ?: WalletItem.CARD,
            name = intent.getStringExtra(EXTRA_NAME).orEmpty(),
            number = intent.getStringExtra(EXTRA_NUMBER).orEmpty(),
            format = intent.getStringExtra(EXTRA_FORMAT)?.takeIf { it != WalletItem.NO_BARCODE } ?: Barcodes.guess(intent.getStringExtra(EXTRA_NUMBER).orEmpty()),
            group = if (intent.getStringExtra(EXTRA_KIND) == WalletItem.ID) "ID" else "",
            colour = WalletItem.COLOURS.random(),
            // a gift card holds money: its balance is in the phone's own currency
            unit = if (intent.getBooleanExtra(EXTRA_GIFT, false)) WalletFormat.currencyCode(this) else "",
        )
        autoFormat = isNew && intent.getStringExtra(EXTRA_FORMAT).isNullOrEmpty()
        // turned sideways, or Android closed the app while the camera was open: everything typed so far comes back
        if (savedInstanceState != null) restoreState(savedInstanceState)
        // an ID card being changed stays out of screenshots and the recent-apps preview
        if (item.isId) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
        // the app was closed and opened again on this screen: an ID card asks for your fingerprint again
        val needsUnlock = savedInstanceState != null && !isNew && item.id !in openedHere && IdLock.needed(this, item)
        if (savedInstanceState == null || !needsUnlock) openedHere.add(item.id)
        // a new gift card: how much is on it, asked straight away
        if (isNew && savedInstanceState == null && intent.getBooleanExtra(EXTRA_GIFT, false)) window.decorView.post { if (!isDestroyed) askGiftBalance() }
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val top = PlentyTopBar(this)
        top.setTitle(getString(if (isNew) R.string.w_new_card else R.string.w_edit_card))
        top.showBack { finish() }
        top.addAction(R.drawable.w_ic_tick, getString(R.string.w_save)) { save() }
        root.addView(top)
        form = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(8), dp(16), dp(40)) }
        root.addView(ScrollView(this).apply { addView(form) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)
        (form.parent as View).setBackgroundColor(page)
        if (needsUnlock) {
            form.visibility = View.INVISIBLE
            form.post {
                IdLock.ask(this, item) {
                    openedHere.add(item.id)
                    form.visibility = View.VISIBLE
                }
            }
        }
        build()
    }

    override fun onResume() {
        super.onResume()
        // the shared code sets the screenshot setting on every resume: an ID card stays hidden whatever it is
        if (item.isId) window.addFlags(android.view.WindowManager.LayoutParams.FLAG_SECURE)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(STATE_ITEM, item.toJson().toString())
        outState.putBoolean(STATE_AUTO, autoFormat)
        outState.putString(STATE_TARGET, photoTarget)
        cameraFile?.let { outState.putString(STATE_CAMERA, it.absolutePath) }
        // new photos are kept in a file each (too big for the saved state); "" is a photo taken off
        val dir = File(cacheDir, "editing").apply { mkdirs() }
        val kept = ArrayList<String>()
        newPhotos.forEach { (which, bytes) ->
            if (bytes == null) kept.add("$which=") else {
                val f = File(dir, "${item.id}-$which")
                try {
                    f.writeBytes(bytes)
                    kept.add("$which=${f.name}")
                } catch (_: Exception) {
                }
            }
        }
        outState.putStringArrayList(STATE_PHOTOS, kept)
    }

    private fun restoreState(s: Bundle) {
        s.getString(STATE_ITEM)?.let { j ->
            try {
                val saved = WalletItem.fromJson(kotlinx.serialization.json.Json.parseToJsonElement(j) as kotlinx.serialization.json.JsonObject)
                // only the card this screen was opened for (a saved state can't change another card)
                if (saved.id == item.id || isNew) item = saved
            } catch (_: Exception) {
            }
        }
        autoFormat = s.getBoolean(STATE_AUTO, autoFormat)
        photoTarget = s.getString(STATE_TARGET) ?: photoTarget
        // only a file this screen made, in its own camera folder
        cameraFile = s.getString(STATE_CAMERA)?.let { File(it) }?.takeIf { it.parentFile?.canonicalPath == File(cacheDir, "camera").canonicalPath }
        val dir = File(cacheDir, "editing")
        s.getStringArrayList(STATE_PHOTOS)?.forEach { e ->
            val which = e.substringBefore('=').takeIf { it == "front" || it == "back" } ?: return@forEach
            val name = e.substringAfter('=', "")
            if (name.isEmpty()) newPhotos[which] = null
            else File(dir, name).takeIf { !name.contains('/') && it.exists() }?.let { newPhotos[which] = it.readBytes() }
        }
    }

    override fun onDestroy() {
        super.onDestroy()
        // the photos kept for a screen that's gone for good
        if (isFinishing) File(cacheDir, "editing").listFiles()?.filter { it.name.startsWith(item.id + "-") }?.forEach { it.delete() }
    }

    // ---------------------------------------------------------------- the form

    private fun field(label: String, value: String, hint: String = "", type: Int = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES, lines: Int = 1, onChange: (String) -> Unit): View {
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(14), dp(10), dp(14), dp(6)) }
        box.addView(text(label, 0.78f, muted))
        box.addView(EditText(this).apply {
            setText(value)
            this.hint = hint
            inputType = if (lines > 1) type or InputType.TYPE_TEXT_FLAG_MULTI_LINE else type
            if (lines > 1) minLines = lines else setSingleLine()
            setTextColor(ink)
            // hint words readable on the card behind them (4.5:1)
            PlentyUi.readableHint(this, card)
            background = null
            setPadding(0, dp(4), 0, dp(6))
            minHeight = dp(48)
            // the field's name is read out with it (and stays when the hint goes)
            contentDescription = label
            // Next moves on through the form; the notes box keeps Enter for new lines
            if (lines == 1) imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_NEXT
            // an ID card's details aren't learned by the keyboard
            if (item.isId) imeOptions = imeOptions or android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) = onChange(s?.toString().orEmpty())
            })
        })
        return box
    }

    private fun line() = View(this).apply { setBackgroundColor(PlentyTheme.mix(card, ink, 0.08f)) }

    private fun group(title: String?, vararg views: View) {
        title?.let { form.addView(label(it)) }
        val p = panel(20)
        views.forEachIndexed { n, v ->
            p.addView(v)
            if (n < views.lastIndex) p.addView(line(), LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1))
        }
        form.addView(p)
    }

    private fun tapRow(title: String, value: String, onClick: () -> Unit, clear: (() -> Unit)? = null) = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(14), dp(12), dp(8), dp(12))
        minimumHeight = dp(52)
        background = ripple(card, 0)
        isClickable = true
        contentDescription = "$title, $value"
        setOnClickListener { onClick() }
        addView(text(title, 1f), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        addView(text(value, 0.9f, textAccent).apply { setPadding(dp(8), 0, dp(6), 0) })
        if (clear != null) addView(PlentyUi.iconButton(this@EditActivity, R.drawable.w_ic_close, getString(R.string.w_clear), muted) { clear() })
    }

    private fun build() {
        form.removeAllViews()
        // what it is
        val kinds = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        listOf(WalletItem.CARD to R.string.w_kind_card, WalletItem.PASS to R.string.w_kind_pass, WalletItem.ID to R.string.w_kind_id).forEach { (k, name) ->
            kinds.addView(chip(getString(name), item.kind == k) {
                item = item.copy(kind = k, share = if (k == WalletItem.ID) "private" else item.share, group = if (k == WalletItem.ID && item.group.isEmpty()) "ID" else item.group)
                build()
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(8) })
        }
        form.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(kinds) }, lp(top = dp(6)))

        // a preview of the barcode, as it'll show
        val pv = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            background = PlentyUi.rounded(this@EditActivity, item.colour, 22)
            setPadding(dp(14), dp(14), dp(14), dp(14))
        }
        val white = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            background = PlentyUi.rounded(this@EditActivity, 0xFFFFFFFF.toInt(), 14)
            setPadding(dp(10), dp(10), dp(10), dp(8))
        }
        preview = ImageView(this).apply { scaleType = ImageView.ScaleType.FIT_CENTER; importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }
        previewText = android.widget.TextView(this).apply { setTextColor(0xFF1F1A16.toInt()); textSize = 13f; typeface = android.graphics.Typeface.MONOSPACE; gravity = Gravity.CENTER }
        white.addView(preview, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(96)))
        white.addView(previewText)
        pv.addView(white, lp())
        form.addView(pv, lp(top = dp(12)))
        drawPreview()

        val isId = item.isId
        group(null,
            field(getString(if (item.isPass) R.string.w_f_pass_name else if (isId) R.string.w_f_id_name else R.string.w_f_name), item.name,
                getString(if (item.isPass) R.string.w_f_pass_name_hint else if (isId) R.string.w_f_id_name_hint else R.string.w_f_name_hint),
                InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_WORDS) { item = item.copy(name = it) },
        )
        // the number and its barcode
        val numberRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        numberRow.addView(field(getString(R.string.w_f_number), item.number, getString(R.string.w_f_number_hint), InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS) {
            item = item.copy(number = it.trim())
            if (autoFormat) item = item.copy(format = Barcodes.guess(item.number))
            drawPreview()
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        numberRow.addView(PlentyUi.iconButton(this, R.drawable.w_ic_scan, getString(R.string.w_add_scan), textAccent) {
            scan.launch(ScanOptions().setPrompt(getString(R.string.w_scan_prompt)).setBeepEnabled(false).setOrientationLocked(false))
        })
        group(getString(R.string.w_s_barcode),
            numberRow,
            tapRow(getString(R.string.w_f_format), Barcodes.label(item.format) + if (autoFormat && item.number.isNotEmpty()) " · " + getString(R.string.w_guessed) else "", { pickFormat() }),
            field(getString(R.string.w_f_shown), item.shown, getString(R.string.w_f_shown_hint)) { item = item.copy(shown = it); drawPreview() },
        )
        // colour
        form.addView(label(getString(R.string.w_s_colour)))
        val swatches = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        WalletItem.COLOURS.forEach { c ->
            val on = c == item.colour
            swatches.addView(FrameLayout(this).apply {
                background = PlentyUi.rounded(this@EditActivity, c, 24, stroke = if (on) ink else 0)
                isClickable = true
                isSelected = on
                contentDescription = getString(R.string.w_colour_n, WalletItem.hex(c))
                if (on) androidx.core.view.ViewCompat.setStateDescription(this, getString(org.fossify.commons.R.string.plenty_selected))
                setOnClickListener { item = item.copy(colour = c); build() }
                if (on) addView(icon(R.drawable.w_ic_tick, CardFace.on(c), 20), FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
            }, LinearLayout.LayoutParams(dp(48), dp(48)).apply { marginEnd = dp(8) })
        }
        form.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(swatches) })

        // where it lives, and money or points
        val rows = ArrayList<View>()
        rows += tapRow(getString(R.string.w_f_group), item.group.ifEmpty { getString(R.string.w_no_group) }, { chooseGroup() })
        if (!isId) {
            val money = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            money.addView(field(getString(R.string.w_balance), item.balance, "0", InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL) { item = item.copy(balance = it.trim()) },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            money.addView(tapRow(getString(R.string.w_f_unit), unitLabel(item.unit), { pickUnit() }), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
            rows += money
        }
        group(getString(R.string.w_s_details), *rows.toTypedArray())

        // dates
        val dates = ArrayList<View>()
        if (item.isPass) {
            dates += tapRow(getString(R.string.w_when), item.whenAt?.let { CardFace.whenText(this, it) } ?: getString(R.string.w_not_set), { pickWhen() },
                item.whenAt?.let { { item = item.copy(whenAt = null); build() } })
            dates += field(getString(R.string.w_where), item.where, getString(R.string.w_f_where_hint)) { item = item.copy(where = it) }
        }
        dates += tapRow(getString(R.string.w_valid_from), item.from?.let { CardFace.date(this, it) } ?: getString(R.string.w_not_set), { pickDate(item.from) { item = item.copy(from = it); build() } },
            item.from?.let { { item = item.copy(from = null); build() } })
        dates += tapRow(getString(R.string.w_expires), item.expiry?.let { CardFace.date(this, it) } ?: getString(R.string.w_not_set), { pickDate(item.expiry) { item = item.copy(expiry = it); build() } },
            item.expiry?.let { { item = item.copy(expiry = null); build() } })
        group(getString(R.string.w_s_dates), *dates.toTypedArray())

        // photos
        group(getString(R.string.w_s_photos), photoRow("front"), photoRow("back"))

        group(getString(R.string.w_notes), field(getString(R.string.w_notes), item.note, getString(R.string.w_f_note_hint), lines = 3) { item = item.copy(note = it) })

        // sharing
        if (!isId && item.isMine) {
            group(getString(R.string.w_s_sharing), tapRow(getString(R.string.w_where_kept), WalletShare.words(this, item), {
                WalletShare.pick(this, item) { share, local -> item = item.copy(share = share, local = local); build() }
            }))
        } else if (isId) {
            form.addView(text(getString(R.string.w_id_private), 0.82f, muted).apply { setPadding(dp(6), dp(12), dp(6), 0) })
        }

        if (!isNew) form.addView(button(getString(R.string.w_delete), R.drawable.w_ic_bin, false) {
            PlentyDialogs.show(this, getString(R.string.w_delete_title, item.name), getString(R.string.w_delete_bin), getString(R.string.w_delete), {
                store.delete(item.id)
                WalletSync.soon(this)
                setResult(Activity.RESULT_OK)
                finish()
            }, getString(android.R.string.cancel))
        }, lp(top = dp(24)))
    }

    private fun toggleRow(title: String, info: String, on: Boolean, set: (Boolean) -> Unit): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        setPadding(dp(14), dp(12), dp(14), dp(12))
        val sw = com.google.android.material.materialswitch.MaterialSwitch(this@EditActivity).apply {
            isChecked = on
            thumbTintList = null
            trackTintList = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_checked), intArrayOf()), intArrayOf(bar, PlentyTheme.mix(card, ink, 0.2f)))
            setOnCheckedChangeListener { _, v -> set(v) }
            contentDescription = title
        }
        val words = LinearLayout(this@EditActivity).apply { orientation = LinearLayout.VERTICAL }
        words.addView(text(title, 1f))
        words.addView(text(info, 0.8f, muted))
        addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        addView(sw)
        isClickable = true
        setOnClickListener { sw.toggle() }
    }

    private fun photoRow(which: String): View {
        val has = if (newPhotos.containsKey(which)) newPhotos[which] != null else store.file(if (which == "front") item.front else item.back) != null
        return tapRow(getString(if (which == "front") R.string.w_front else R.string.w_back), getString(if (has) R.string.w_photo_change else R.string.w_photo_add), {
            photoTarget = which
            PlentyDialogs.choose(this, getString(if (which == "front") R.string.w_front else R.string.w_back), null, listOf(
                PlentyChoice(getString(R.string.w_photo_take), null, false, R.drawable.w_ic_photo) {
                    // the app has the camera permission (for scanning), so taking a photo needs it granted too
                    if (checkSelfPermission(android.Manifest.permission.CAMERA) == android.content.pm.PackageManager.PERMISSION_GRANTED) launchCamera()
                    else askCamera.launch(android.Manifest.permission.CAMERA)
                },
                PlentyChoice(getString(R.string.w_photo_choose), null, false, R.drawable.w_ic_folder) { pickPhoto.launch("image/*") },
            ))
        }, if (has) ({ newPhotos[which] = null; build() }) else null)
    }

    private fun launchCamera() {
        val dir = File(cacheDir, "camera").apply { mkdirs() }
        val f = File(dir, "photo-${System.currentTimeMillis()}.jpg")
        cameraFile = f
        try {
            takePhoto.launch(FileProvider.getUriForFile(this, "$packageName.provider", f))
        } catch (_: Exception) {
            toast(R.string.w_no_camera)
        }
    }

    private fun gotPhoto(bytes: ByteArray) {
        val which = photoTarget
        ensureBackgroundThread {
            val small = BarcodeImages.shrinkPhoto(bytes)
            // a photo of the card often shows its barcode: offer it when there's no number yet
            val found = if (item.number.isEmpty()) BarcodeImages.decodeFile(bytes)?.let { BarcodeImages.find(it) }.orEmpty() else emptyList()
            runOnUiThread {
                newPhotos[which] = small
                found.firstOrNull()?.let { f ->
                    item = item.copy(number = f.text, format = f.format)
                    autoFormat = false
                    toast(R.string.w_found_on_photo)
                }
                build()
            }
        }
    }

    private fun drawPreview() {
        val i = item
        previewText.text = i.caption.ifEmpty { getString(R.string.w_f_number_hint) }
        if (!i.hasBarcode) {
            preview.setImageDrawable(null)
            preview.visibility = View.GONE
            return
        }
        preview.visibility = View.VISIBLE
        val square = Barcodes.isSquare(i.format)
        val bmp = BarcodeImages.draw(i.number, i.format, if (square) 240 else 600, if (square) 240 else 160)
        if (bmp == null) {
            preview.setImageDrawable(null)
            previewText.text = getString(R.string.w_cant_draw, Barcodes.label(i.format))
        } else preview.setImageBitmap(bmp)
    }

    private fun pickFormat() {
        val keys = Barcodes.FORMATS.keys.toList()
        PlentyDialogs.choose(this, getString(R.string.w_f_format), null, keys.map { k ->
            PlentyChoice(Barcodes.label(k)) {
                item = item.copy(format = k)
                autoFormat = false
                build()
            }
        }, picked = keys.indexOf(item.format))
    }

    private fun unitLabel(u: String) = when {
        u.isEmpty() -> getString(R.string.w_unit_none)
        u.equals("points", true) -> getString(R.string.w_unit_points)
        else -> u
    }

    private fun askGiftBalance() {
        val field = android.widget.EditText(this).apply {
            inputType = InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
            hint = "50.00"
            contentDescription = getString(R.string.w_gift_how_much)
            setTextColor(ink)
            PlentyUi.readableHint(this)
            isSingleLine = true
            minHeight = dp(48)
            imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
        }
        val box = android.widget.FrameLayout(this).apply { setPadding(dp(22), dp(6), dp(22), 0); addView(field) }
        PlentyAlertBuilder(this).setTitle(R.string.w_gift_how_much).setMessage(R.string.w_gift_how_much_text).setView(box)
            .setPositiveButton(R.string.w_save) { _, _ ->
                Balance.parse(field.text.toString())?.let { item = item.copy(balance = Balance.write(it, true)); build() }
            }
            .setNegativeButton(R.string.w_later, null)
            .show()
        field.requestFocus()
    }

    private fun pickUnit() {
        val local = WalletFormat.currencyCode(this)
        val units = listOf("", "points", local) + listOf("AUD", "NZD", "USD", "EUR", "GBP").filter { it != local }
        PlentyDialogs.choose(this, getString(R.string.w_f_unit), null, units.map { u ->
            PlentyChoice(unitLabel(u)) {
                item = item.copy(unit = u)
                build()
            }
        }, picked = units.indexOf(item.unit))
    }

    private fun chooseGroup() {
        val groups = store.groups()
        val names = listOf(getString(R.string.w_no_group)) + groups + getString(R.string.w_new_group)
        val picked = if (item.group.isEmpty()) 0 else groups.indexOf(item.group).let { if (it < 0) -1 else it + 1 }
        PlentyDialogs.choose(this, getString(R.string.w_f_group), null, names.mapIndexed { n, name ->
            PlentyChoice(name, null, false, if (n == names.lastIndex) R.drawable.w_ic_add else null) {
                when (n) {
                    0 -> { item = item.copy(group = ""); build() }
                    names.lastIndex -> CardMenu.newGroup(this) { g -> item = item.copy(group = g); build() }
                    else -> { item = item.copy(group = groups[n - 1]); build() }
                }
            }
        }, picked = picked)
    }

    private fun pickDate(start: Long?, done: (Long) -> Unit) {
        val c = Calendar.getInstance().apply { start?.let { timeInMillis = it } }
        DatePickerDialog(this, { _, y, m, d ->
            val out = Calendar.getInstance().apply { clear(); set(y, m, d, 12, 0) }
            done(out.timeInMillis)
        }, c.get(Calendar.YEAR), c.get(Calendar.MONTH), c.get(Calendar.DAY_OF_MONTH)).apply { weekStart(this) }.show()
    }

    private fun pickWhen() {
        val c = Calendar.getInstance().apply { item.whenAt?.let { timeInMillis = it } }
        DatePickerDialog(this, { _, y, m, d ->
            TimePickerDialog(this, { _, h, min ->
                val out = Calendar.getInstance().apply { clear(); set(y, m, d, h, min) }
                item = item.copy(whenAt = out.timeInMillis)
                build()
            }, c.get(Calendar.HOUR_OF_DAY), c.get(Calendar.MINUTE), org.plentysoftware.theme.PlentyRegion.use24Hour(this)).show()
        }, c.get(Calendar.YEAR), c.get(Calendar.MONTH), c.get(Calendar.DAY_OF_MONTH)).apply { weekStart(this) }.show()
    }

    /** The calendar's weeks start on the day set in Format. */
    private fun weekStart(d: DatePickerDialog) {
        try {
            d.datePicker.firstDayOfWeek = org.plentysoftware.theme.PlentyRegion.firstDayOfWeek(this)
        } catch (_: Exception) {
        }
    }

    private fun save() {
        var i = item
        if (i.name.isBlank()) {
            toast(R.string.w_needs_name)
            return
        }
        if (i.hasBarcode && !Barcodes.canDraw(i.number, i.format)) {
            PlentyDialogs.show(this, getString(R.string.w_cant_draw_title), getString(R.string.w_cant_draw, Barcodes.label(i.format)), getString(R.string.w_use_code128), {
                item = item.copy(format = "CODE_128")
                save()
            }, getString(android.R.string.cancel))
            return
        }
        i = i.copy(name = i.name.trim().take(80), note = i.note.trim().take(4000))
        newPhotos.forEach { (which, bytes) ->
            val name = bytes?.let { store.saveFile(i.id, which, it) } ?: ""
            i = if (which == "front") i.copy(front = name, frontHash = "") else i.copy(back = name, backHash = "")
        }
        val old = store.get(i.id)
        store.put(i)
        if (old != null) {
            if (old.front != i.front) store.dropFile(old.front)
            if (old.back != i.back) store.dropFile(old.back)
        }
        WalletSync.soon(this)
        if (isNew) startActivity(CardActivity.intent(this, i.id))
        setResult(Activity.RESULT_OK)
        finish()
    }

    companion object {
        private const val EXTRA_ID = "id"
        private const val EXTRA_KIND = "kind"
        private const val EXTRA_NAME = "name"
        private const val EXTRA_NUMBER = "number"
        private const val EXTRA_FORMAT = "format"
        private const val EXTRA_GIFT = "gift"
        private const val STATE_ITEM = "item"
        private const val STATE_AUTO = "auto"
        private const val STATE_TARGET = "target"
        private const val STATE_CAMERA = "camera"
        private const val STATE_PHOTOS = "photos"
        /** A photo picked from the phone: anything bigger isn't a photo of a card. */
        private const val MAX_PHOTO = 40L * 1024 * 1024
        /** ID cards opened on this screen since the app started (asked for already). */
        private val openedHere = java.util.Collections.synchronizedSet(HashSet<String>())

        fun startEdit(a: Activity, id: String) = a.startActivity(Intent(a, EditActivity::class.java).putExtra(EXTRA_ID, id))

        fun startNew(a: Activity, number: String = "", format: String = "", kind: String = WalletItem.CARD, name: String = "", gift: Boolean = false) =
            a.startActivity(Intent(a, EditActivity::class.java).putExtra(EXTRA_NUMBER, number).putExtra(EXTRA_FORMAT, format.takeIf { it != WalletItem.NO_BARCODE } ?: "")
                .putExtra(EXTRA_KIND, kind).putExtra(EXTRA_NAME, name).putExtra(EXTRA_GIFT, gift))

    }
}
