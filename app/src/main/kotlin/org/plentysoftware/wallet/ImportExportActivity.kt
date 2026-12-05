package org.plentysoftware.wallet

import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import androidx.activity.result.contract.ActivityResultContracts
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance

/**
 * Import and export: which other apps' files Plenty Wallet reads and writes, and the barcodes it handles. Nothing
 * is locked in: everything can go out as Plenty Wallet's own backup, a Catima backup, passes, or a spreadsheet.
 */
class ImportExportActivity : WalletBaseActivity() {
    private val pickImport = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri -> uri?.let { ReceiveActivity.handle(this, it, null) } }
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val top = PlentyTopBar(this)
        top.setTitle(getString(R.string.w_data_apps_row))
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

    /** Export: the picker, where you choose the file and tick the cards (the same screen as Your data's Export a selection). */
    private fun export() {
        if (WalletStore.get(this).all().none { it.isMine }) {
            // said where it can't be missed (a toast goes by too quickly), with the way to add one
            org.plentysoftware.ui.PlentyDialogs.show(this, getString(R.string.w_export), getString(R.string.w_nothing_to_export),
                getString(R.string.w_import), { pickImport.launch(arrayOf("*/*")) }, getString(android.R.string.cancel))
            return
        }
        startActivity(android.content.Intent(this, ExportPickActivity::class.java))
    }
}
