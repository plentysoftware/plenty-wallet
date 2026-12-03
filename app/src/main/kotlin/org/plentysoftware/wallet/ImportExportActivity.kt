package org.plentysoftware.wallet

import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.appcompat.app.AlertDialog
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Import and export: which other apps' files Plenty Wallet reads and writes, and the barcodes it handles. Nothing
 * is locked in: everything can go out as Plenty Wallet's own backup, a Catima backup, passes, or a spreadsheet.
 */
class ImportExportActivity : WalletBaseActivity() {
    private var pending: ByteArray? = null
    private val pickImport = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { ReceiveActivity.handle(this, it, null) } }
    private val save = registerForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri ->
        val data = pending ?: return@registerForActivityResult
        pending = null
        if (uri == null) return@registerForActivityResult
        ensureBackgroundThread {
            val ok = try {
                contentResolver.openOutputStream(uri)?.use { it.write(data) } != null
            } catch (_: Exception) {
                false
            }
            runOnUiThread { toast(if (ok) R.string.w_exported else R.string.w_cant_save) }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val top = PlentyTopBar(this)
        top.setTitle(getString(R.string.w_import_export))
        top.showBack { finish() }
        root.addView(top)
        val body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), dp(12), dp(16), dp(32)) }
        root.addView(ScrollView(this).apply { addView(body); setBackgroundColor(page) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        setContentView(root)
        window.setStatusBarAppearance(PlentyTheme.shownBarColor(this))
        window.setNavigationBarAppearance(page)

        body.addView(text(getString(R.string.w_ie_intro), 0.92f, muted).apply { setPadding(dp(4), 0, dp(4), 0) })
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        buttons.addView(button(getString(R.string.w_import), R.drawable.w_ic_import, true) { pickImport.launch(arrayOf("*/*")) }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(button(getString(R.string.w_export), R.drawable.w_ic_export, false) { export() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(10) })
        body.addView(buttons, lp(top = dp(14)))

        body.addView(label(getString(R.string.w_ie_apps)))
        val formats = panel(22)
        val rows = listOf(
            Triple(R.string.w_fmt_plenty, R.string.w_fmt_plenty_info, true),
            Triple(R.string.w_fmt_catima, R.string.w_fmt_catima_info, true),
            Triple(R.string.w_fmt_fosswallet, R.string.w_fmt_fosswallet_info, true),
            Triple(R.string.w_fmt_passandroid, R.string.w_fmt_passandroid_info, false),
            Triple(R.string.w_fmt_pkpass, R.string.w_fmt_pkpass_info, true),
            Triple(R.string.w_fmt_csv, R.string.w_fmt_csv_info, true),
            Triple(R.string.w_fmt_picture, R.string.w_fmt_picture_info, false),
        )
        rows.forEachIndexed { n, (name, info, out) ->
            formats.addView(LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(14), dp(12), dp(14), dp(12))
                val words = LinearLayout(this@ImportExportActivity).apply { orientation = LinearLayout.VERTICAL }
                words.addView(text(getString(name), 1f))
                words.addView(text(getString(info), 0.8f, muted))
                addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                addView(text(getString(if (out) R.string.w_in_and_out else R.string.w_in_only), 0.78f, if (out) softInk else muted, bold = out).apply {
                    background = org.plentysoftware.ui.PlentyUi.rounded(this@ImportExportActivity, if (out) soft else PlentyTheme.mix(card, ink, 0.06f), 10)
                    setPadding(dp(9), dp(5), dp(9), dp(5))
                })
            })
            if (n < rows.lastIndex) formats.addView(View(this).apply { setBackgroundColor(PlentyTheme.mix(card, ink, 0.08f)) }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 1))
        }
        body.addView(formats)

        body.addView(label(getString(R.string.w_ie_barcodes)))
        val codes = text(Barcodes.FORMATS.values.joinToString("  ·  "), 0.92f, softInk).apply { setPadding(dp(16), dp(14), dp(16), dp(14)); setLineSpacing(dp(4).toFloat(), 1f) }
        body.addView(panel(22).apply { addView(codes) })
        body.addView(text(getString(R.string.w_ie_also_share), 0.82f, muted).apply { setPadding(dp(6), dp(14), dp(6), 0) })
    }

    private fun stamp() = SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date())

    private fun export() {
        val store = WalletStore.get(this)
        val mine = store.all().filter { it.isMine }
        if (mine.isEmpty()) {
            // said where it can't be missed (a toast goes by too quickly), with the way to add one
            org.plentysoftware.ui.PlentyDialogs.show(this, getString(R.string.w_export), getString(R.string.w_nothing_to_export),
                getString(R.string.w_import), { pickImport.launch(arrayOf("*/*")) }, getString(android.R.string.cancel))
            return
        }
        val withPass = mine.filter { store.file(it.pass) != null }
        val options = ArrayList<Pair<String, () -> Unit>>()
        options += getString(R.string.w_fmt_plenty) to { make("plenty-wallet-${stamp()}.zip") { WalletBackup.write(WalletData.outgoing(this, mine)) } }
        options += getString(R.string.w_fmt_catima) to { catima(mine.filter { !it.isPass }) }
        if (withPass.isNotEmpty()) options += getString(R.string.w_fmt_pkpass) to {
            make(if (withPass.size == 1) withPass[0].name.replace(Regex("[\\\\/:*?\"<>|]"), "_") + ".pkpass" else "passes-${stamp()}.pkpasses") {
                if (withPass.size == 1) store.file(withPass[0].pass)!!.readBytes()
                else PkPass.zip(withPass.mapIndexed { n, i -> "${n + 1}.pkpass" to store.file(i.pass)!!.readBytes() }.toMap())
            }
        }
        options += getString(R.string.w_fmt_csv) to { make("plenty-wallet-${stamp()}.csv") { CardCsv.write(mine) } }
        AlertDialog.Builder(this).setTitle(R.string.w_export_as).setItems(options.map { it.first }.toTypedArray()) { _, n -> options[n].second() }.showPlenty(this)
    }

    private fun catima(cards: List<WalletItem>) {
        val field = EditText(this).apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            hint = getString(R.string.w_password_optional)
            setTextColor(ink)
            setHintTextColor(muted)
        }
        val box = FrameLayout(this).apply { setPadding(dp(20), dp(8), dp(20), 0); addView(field) }
        AlertDialog.Builder(this).setTitle(R.string.w_fmt_catima).setMessage(R.string.w_catima_password_text).setView(box)
            .setPositiveButton(R.string.w_export) { _, _ ->
                val pw = field.text.toString().takeIf { it.isNotEmpty() }?.toCharArray()
                make("catima-${stamp()}.zip") { CatimaFormat.write(WalletData.outgoing(this, cards), pw) }
            }
            .setNegativeButton(android.R.string.cancel, null).showPlenty(this)
    }

    private fun make(name: String, build: () -> ByteArray) {
        toast(R.string.w_preparing)
        ensureBackgroundThread {
            val bytes = try { build() } catch (_: Exception) { null }
            runOnUiThread {
                if (bytes == null) toast(R.string.w_cant_save) else {
                    pending = bytes
                    save.launch(name)
                }
            }
        }
    }
}
