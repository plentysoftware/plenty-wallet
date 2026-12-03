package org.plentysoftware.wallet

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.widget.EditText
import android.widget.FrameLayout
import androidx.appcompat.app.AlertDialog
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * Files handed to Plenty Wallet from other apps: a .pkpass from an email or a browser, a screenshot or PDF of a
 * ticket shared to it, another wallet app's backup. Passes are added and opened; pictures go to a new card with
 * the barcode found on them; backups are added after a check.
 */
class ReceiveActivity : WalletBaseActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val uri: Uri? = when (intent?.action) {
            Intent.ACTION_SEND -> if (android.os.Build.VERSION.SDK_INT >= 33) intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
                else @Suppress("DEPRECATION") intent.getParcelableExtra(Intent.EXTRA_STREAM)
            Intent.ACTION_VIEW -> intent.data
            else -> null
        }
        if (uri == null) {
            // shared words: a card number someone copied
            val words = intent?.getStringExtra(Intent.EXTRA_TEXT)?.trim()
            if (!words.isNullOrEmpty() && words.length < 300) EditActivity.startNew(this, number = words)
            finish()
            return
        }
        handle(this, uri, intent.type) { finish() }
    }

    companion object {
        /** Reads [uri] and does the right thing with it, then calls [done]. */
        fun handle(a: WalletBaseActivity, uri: Uri, mime: String?, done: () -> Unit = {}) {
            a.toast(R.string.w_opening)
            ensureBackgroundThread {
                val (bytes, name, type) = try {
                    WalletImport.readUri(a, uri)
                } catch (e: Exception) {
                    a.runOnUiThread { a.toast(e.message ?: a.getString(R.string.w_cant_open)); done() }
                    return@ensureBackgroundThread
                }
                val kind = Sniff.kind(bytes, name, mime ?: type)
                when (kind) {
                    Sniff.Kind.IMAGE, Sniff.Kind.PDF -> {
                        val found = try {
                            if (kind == Sniff.Kind.PDF) BarcodeImages.findInPdf(a, bytes) else BarcodeImages.decodeFile(bytes)?.let { BarcodeImages.find(it) }.orEmpty()
                        } catch (_: Exception) {
                            emptyList()
                        }
                        a.runOnUiThread {
                            val title = name?.substringBeforeLast('.')?.replace('_', ' ')?.replace('-', ' ')?.trim().orEmpty()
                            if (found.isEmpty()) {
                                PlentyDialogs.show(a, a.getString(R.string.w_no_barcode_title), a.getString(R.string.w_no_barcode_text), a.getString(R.string.w_add_type),
                                    { EditActivity.startNew(a); done() }, a.getString(android.R.string.cancel), { done() })?.setOnDismissListener { done() }
                            } else {
                                // a PDF or a screenshot is usually a ticket
                                EditActivity.startNew(a, number = found[0].text, format = found[0].format,
                                    kind = if (kind == Sniff.Kind.PDF || found[0].format in Barcodes.TWO_D) WalletItem.PASS else WalletItem.CARD,
                                    name = if (kind == Sniff.Kind.PDF) title else "")
                                done()
                            }
                        }
                    }
                    else -> importBytes(a, bytes, name, mime ?: type, null, done)
                }
            }
        }

        /** Adds the cards and passes in a file (asking for a Catima backup's password if it has one). */
        fun importBytes(a: WalletBaseActivity, bytes: ByteArray, name: String?, mime: String?, password: CharArray?, done: () -> Unit) {
            ensureBackgroundThread {
                try {
                    val incoming = WalletImport.read(a, bytes, name, mime, password)
                    val single = incoming.singleOrNull()
                    val before = WalletStore.get(a).all().map { it.id }.toSet()
                    val added = WalletStore.get(a).addAll(incoming)
                    org.plentysoftware.connect.ConnectSync.soon(a)
                    a.runOnUiThread {
                        val new = WalletStore.get(a).all().firstOrNull { it.id !in before }
                        when {
                            single != null && new != null -> a.startActivity(CardActivity.intent(a, new.id))
                            single != null && added == 0 -> a.toast(R.string.w_already_have)
                            else -> a.toast(a.resources.getQuantityString(R.plurals.w_imported, added, added))
                        }
                        done()
                    }
                } catch (e: CatimaFormat.NeedsPassword) {
                    a.runOnUiThread { askPassword(a, password != null) { pw -> if (pw == null) done() else importBytes(a, bytes, name, mime, pw, done) } }
                } catch (e: Exception) {
                    a.runOnUiThread {
                        PlentyDialogs.show(a, a.getString(R.string.w_cant_import), e.message ?: a.getString(R.string.w_unknown_file), a.getString(android.R.string.ok), { done() })?.setOnDismissListener { done() }
                    }
                }
            }
        }

        private fun askPassword(a: WalletBaseActivity, wrong: Boolean, done: (CharArray?) -> Unit) {
            val field = EditText(a).apply {
                inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
                hint = a.getString(R.string.w_password)
                setTextColor(a.ink)
                setHintTextColor(a.muted)
            }
            val box = FrameLayout(a).apply { setPadding(a.dp(20), a.dp(8), a.dp(20), 0); addView(field) }
            var answered = false
            AlertDialog.Builder(a).setTitle(if (wrong) R.string.w_password_wrong else R.string.w_password_title).setMessage(R.string.w_password_text).setView(box)
                .setPositiveButton(R.string.w_open) { _, _ -> answered = true; done(field.text.toString().toCharArray()) }
                .setNegativeButton(android.R.string.cancel, null)
                .setOnDismissListener { if (!answered) done(null) }
                .showPlenty(a)
        }
    }
}
