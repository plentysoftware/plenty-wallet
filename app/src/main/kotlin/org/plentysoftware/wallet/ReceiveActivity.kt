package org.plentysoftware.wallet

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.widget.EditText
import android.widget.FrameLayout
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyAlertBuilder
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
                    Sniff.Kind.PDF -> {
                        val tickets = try { BarcodeImages.ticketsInPdf(a, bytes) } catch (_: Exception) { emptyList() }
                        a.runOnUiThread { pdfTickets(a, tickets, Tickets.title(name), done) }
                    }
                    Sniff.Kind.IMAGE -> {
                        val found = try { BarcodeImages.barcodesInPicture(bytes) } catch (_: Exception) { emptyList() }
                        a.runOnUiThread { pictureCodes(a, found, done) }
                    }
                    else -> importBytes(a, bytes, name, mime ?: type, null, done)
                }
            }
        }

        private fun noBarcode(a: WalletBaseActivity, done: () -> Unit) {
            PlentyDialogs.show(a, a.getString(R.string.w_no_barcode_title), a.getString(R.string.w_no_barcode_text), a.getString(R.string.w_add_type),
                { EditActivity.startNew(a); done() }, a.getString(android.R.string.cancel), { done() })?.setOnDismissListener { done() }
        }

        /**
         * A PDF ticket: one ticket is added (with its page as the picture) and opened to check its name; several are
         * offered all at once or one by one.
         */
        fun pdfTickets(a: WalletBaseActivity, tickets: List<BarcodeImages.Ticket>, title: String, done: () -> Unit) {
            if (tickets.isEmpty()) return noBarcode(a, done)
            fun add(list: List<BarcodeImages.Ticket>) {
                ensureBackgroundThread {
                    val store = WalletStore.get(a)
                    val before = store.all().map { it.id }.toSet()
                    val added = store.addAll(Tickets.incoming(a, list, title))
                    WalletSync.soon(a)
                    a.runOnUiThread {
                        val new = store.all().filter { it.id !in before }
                        when {
                            added == 0 -> a.toast(R.string.w_already_have)
                            new.size == 1 -> { a.startActivity(CardActivity.intent(a, new[0].id)); EditActivity.startEdit(a, new[0].id) }
                            else -> a.toast(a.resources.getQuantityString(R.plurals.w_added_tickets, added, added))
                        }
                        done()
                    }
                }
            }
            if (tickets.size == 1) return add(tickets)
            val names = tickets.mapIndexed { n, t -> a.getString(R.string.w_ticket_pick_row, n + 1, t.pageNumber) }.toTypedArray()
            val on = BooleanArray(tickets.size) { true }
            var answered = false
            PlentyAlertBuilder(a).setTitle(a.resources.getQuantityString(R.plurals.w_found_tickets, tickets.size, tickets.size))
                .setMultiChoiceItems(names, on) { _, n, c -> on[n] = c }
                .setPositiveButton(R.string.w_add) { _, _ ->
                    answered = true
                    val pick = tickets.filterIndexed { n, _ -> on[n] }
                    if (pick.isEmpty()) done() else add(pick)
                }
                .setNegativeButton(android.R.string.cancel, null)
                .setOnDismissListener { if (!answered) done() }
                .show()
        }

        /** A photo or screenshot: its barcode goes to a new card; with several on it, you pick which. */
        fun pictureCodes(a: WalletBaseActivity, found: List<Barcodes.Found>, done: () -> Unit) {
            fun start(f: Barcodes.Found) {
                EditActivity.startNew(a, number = f.text, format = f.format, kind = if (f.format in Barcodes.TWO_D) WalletItem.PASS else WalletItem.CARD)
                done()
            }
            when (found.size) {
                0 -> noBarcode(a, done)
                1 -> start(found[0])
                else -> {
                    var answered = false
                    val names = found.map { "${Barcodes.label(it.format)} · ${it.text.take(28)}${if (it.text.length > 28) "…" else ""}" }.toTypedArray()
                    PlentyAlertBuilder(a).setTitle(R.string.w_which_barcode).setItems(names) { _, n -> answered = true; start(found[n]) }
                        .setOnDismissListener { if (!answered) done() }
                        .show()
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
                    WalletSync.soon(a)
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
                contentDescription = a.getString(R.string.w_password)
                setTextColor(a.ink)
                org.plentysoftware.ui.PlentyUi.readableHint(this)
                isSingleLine = true
                minHeight = a.dp(48)
                imeOptions = android.view.inputmethod.EditorInfo.IME_ACTION_DONE
            }
            val box = FrameLayout(a).apply { setPadding(a.dp(20), a.dp(8), a.dp(20), 0); addView(field) }
            var answered = false
            PlentyAlertBuilder(a).setTitle(if (wrong) R.string.w_password_wrong else R.string.w_password_title).setMessage(R.string.w_password_text).setView(box)
                .setPositiveButton(R.string.w_open) { _, _ -> answered = true; done(field.text.toString().toCharArray()) }
                .setNegativeButton(android.R.string.cancel, null)
                .setOnDismissListener { if (!answered) done(null) }
                .show()
        }
    }
}
