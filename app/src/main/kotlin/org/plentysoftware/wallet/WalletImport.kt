package org.plentysoftware.wallet

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.ParcelFileDescriptor
import java.io.File

/** Pictures of barcodes, both ways: drawing a card's barcode, and finding one in a photo, screenshot or PDF. */
object BarcodeImages {
    /** The barcode as a picture, black on white, [width] wide (null if it can't be drawn). */
    fun draw(number: String, format: String, width: Int, height: Int): Bitmap? = try {
        Barcodes.encode(number, format, width, height)?.let { m ->
            val px = IntArray(m.width * m.height)
            for (y in 0 until m.height) {
                val row = y * m.width
                for (x in 0 until m.width) px[row + x] = if (m.get(x, y)) Color.BLACK else Color.WHITE
            }
            Bitmap.createBitmap(px, m.width, m.height, Bitmap.Config.ARGB_8888)
        }
    } catch (_: Exception) {
        null
    }

    /** Barcodes in a picture. Big pictures are shrunk first (a 12 MP photo has far more than a barcode needs). */
    fun find(bitmap: Bitmap): List<Barcodes.Found> {
        val tries = listOf(1600, 2600, 1000)
        for (max in tries) {
            val scale = minOf(1f, max.toFloat() / maxOf(bitmap.width, bitmap.height))
            val b = if (scale < 1f) Bitmap.createScaledBitmap(bitmap, (bitmap.width * scale).toInt().coerceAtLeast(1), (bitmap.height * scale).toInt().coerceAtLeast(1), true) else bitmap
            val px = IntArray(b.width * b.height)
            b.getPixels(px, 0, b.width, 0, 0, b.width, b.height)
            val found = Barcodes.find(px, b.width, b.height)
            if (found.isNotEmpty()) return found
            if (scale >= 1f) break
        }
        return emptyList()
    }

    fun decodeFile(bytes: ByteArray): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(bytes, 0, bytes.size, bounds)
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / sample > 3000) sample *= 2
        return BitmapFactory.decodeByteArray(bytes, 0, bytes.size, BitmapFactory.Options().apply { inSampleSize = sample })
    }

    /** One ticket found in a file: its barcode, and a picture of the page it's on (a PDF's), kept as the pass's front. */
    class Ticket(val found: Barcodes.Found, val page: ByteArray?, val pageNumber: Int)

    /**
     * The tickets on a page: usually its best barcode (a ticket often has a QR code and a plain barcode of the same
     * thing), but every 2D code when a page holds several tickets.
     */
    fun ticketsOn(found: List<Barcodes.Found>): List<Barcodes.Found> {
        val twoD = found.filter { it.format in Barcodes.TWO_D }
        return if (twoD.size > 1) twoD else found.take(1)
    }

    /**
     * Every ticket in a PDF (the first [maxPages] pages): one per barcode, the same barcode twice counted once, each
     * with a picture of its page so the seat, gate and small print are still there to read.
     */
    fun ticketsInPdf(context: Context, bytes: ByteArray, maxPages: Int = 20): List<Ticket> {
        val tmp = File(context.cacheDir, "ticket-${System.nanoTime()}.pdf")
        tmp.writeBytes(bytes)
        val out = ArrayList<Ticket>()
        val seen = HashSet<String>()
        try {
            ParcelFileDescriptor.open(tmp, ParcelFileDescriptor.MODE_READ_ONLY).use { fd ->
                PdfRenderer(fd).use { pdf ->
                    for (i in 0 until minOf(pdf.pageCount, maxPages)) {
                        pdf.openPage(i).use { page ->
                            val scale = 200f / 72f
                            val w = (page.width * scale).toInt().coerceAtMost(2400).coerceAtLeast(1)
                            val h = (page.height * w.toFloat() / page.width).toInt().coerceAtLeast(1)
                            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                            Canvas(bmp).drawColor(Color.WHITE)
                            page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                            val here = ticketsOn(find(bmp)).filter { seen.add(it.format + "\u0000" + it.text) }
                            if (here.isNotEmpty()) {
                                val pic = pagePicture(bmp)
                                here.forEach { out += Ticket(it, pic, i + 1) }
                            }
                            bmp.recycle()
                        }
                    }
                }
            }
        } finally {
            tmp.delete()
        }
        return out
    }

    /** A page kept as a pass's picture: about 1600 px tall at most, JPEG. */
    private fun pagePicture(b: Bitmap): ByteArray {
        val scale = minOf(1f, 1600f / maxOf(b.width, b.height))
        val s = if (scale < 1f) Bitmap.createScaledBitmap(b, (b.width * scale).toInt().coerceAtLeast(1), (b.height * scale).toInt().coerceAtLeast(1), true) else b
        val out = java.io.ByteArrayOutputStream()
        s.compress(Bitmap.CompressFormat.JPEG, 82, out)
        if (s !== b) s.recycle()
        return out.toByteArray()
    }

    /** The barcodes in a photo or screenshot, each once (a screenshot of two tickets has two). */
    fun barcodesInPicture(bytes: ByteArray): List<Barcodes.Found> = decodeFile(bytes)?.let { find(it) }.orEmpty()

    /** A photo for a card's front or back, made small enough to keep and sync (about 1600 px, JPEG). */
    fun shrinkPhoto(bytes: ByteArray): ByteArray {
        val b = decodeFile(bytes) ?: return bytes
        val scale = minOf(1f, 1600f / maxOf(b.width, b.height))
        val s = if (scale < 1f) Bitmap.createScaledBitmap(b, (b.width * scale).toInt(), (b.height * scale).toInt(), true) else b
        val out = java.io.ByteArrayOutputStream()
        s.compress(Bitmap.CompressFormat.JPEG, 85, out)
        return out.toByteArray()
    }
}

/** Reading any file someone gives Plenty Wallet into cards and passes. */
object WalletImport {
    class Problem(message: String) : Exception(message)

    fun readUri(context: Context, uri: Uri): Triple<ByteArray, String?, String?> {
        val cr = context.contentResolver
        // never this app's own files: another app could hand Wallet a file:// address inside its private storage
        // (or its own FileProvider) and have it read back as a "card"
        if (uri.scheme.equals("file", true)) {
            val path = java.io.File(uri.path ?: "").canonicalPath
            val own = java.io.File(context.applicationInfo.dataDir).canonicalPath
            if (path.startsWith(own + "/") || path == own) throw Problem(context.getString(R.string.w_cant_open))
        }
        if (uri.authority?.startsWith(context.packageName) == true) throw Problem(context.getString(R.string.w_cant_open))
        val bytes = cr.openInputStream(uri)?.use { org.plentysoftware.share.PlentyFiles.readLimited(it) } ?: throw Problem(context.getString(R.string.w_cant_open))
        var name: String? = null
        try {
            cr.query(uri, arrayOf(android.provider.OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) name = c.getString(0) }
        } catch (_: Exception) {
        }
        return Triple(bytes, name ?: uri.lastPathSegment, cr.getType(uri))
    }

    /**
     * The cards and passes in a file: a .pkpass, a .pkpasses bundle or PassAndroid export, our own backup, a Catima
     * backup (with [password] if it has one), or a spreadsheet. Throws [CatimaFormat.NeedsPassword] when a password
     * is needed, and [Problem] with plain words when the file isn't one of these.
     */
    fun read(context: Context, bytes: ByteArray, name: String?, mime: String?, password: CharArray?): List<Incoming> {
        return when (Sniff.kind(bytes, name, mime)) {
            Sniff.Kind.PASS -> listOf(passIncoming(bytes))
            Sniff.Kind.PASS_BUNDLE -> PkPass.splitBundle(bytes).mapNotNull { b -> try { passIncoming(b) } catch (_: Exception) { null } }
                .ifEmpty { throw Problem(context.getString(R.string.w_no_passes)) }
            Sniff.Kind.WALLET_BACKUP -> WalletBackup.read(PkPass.unzip(bytes, org.plentysoftware.share.PlentyFiles.MAX_BYTES))
            Sniff.Kind.CATIMA -> CatimaFormat.read(bytes, password).ifEmpty { throw Problem(context.getString(R.string.w_no_cards_in_file)) }
            Sniff.Kind.CSV -> CardCsv.read(PkPass.text(bytes)).ifEmpty { throw Problem(context.getString(R.string.w_no_cards_in_file)) }
            Sniff.Kind.PDF -> Tickets.incoming(context, BarcodeImages.ticketsInPdf(context, bytes), Tickets.title(name))
                .ifEmpty { throw Problem(context.getString(R.string.w_no_barcode_text)) }
            Sniff.Kind.IMAGE -> BarcodeImages.barcodesInPicture(bytes).map { f ->
                Incoming(WalletItem(name = Tickets.pictureName(name).ifEmpty { context.getString(R.string.w_new_card) }, number = f.text, format = f.format,
                    kind = if (f.format in Barcodes.TWO_D) WalletItem.PASS else WalletItem.CARD))
            }.ifEmpty { throw Problem(context.getString(R.string.w_no_barcode_text)) }
            Sniff.Kind.UNKNOWN -> throw Problem(context.getString(R.string.w_unknown_file))
        }
    }

    fun passIncoming(bytes: ByteArray): Incoming {
        val p = PkPass.parse(bytes)
        return Incoming(PkPass.toItem(p, ""), pass = bytes)
    }
}

/** Tickets from a PDF or a picture, made into passes. */
object Tickets {
    /** A file's name made into a title: "Cowboys_v_Broncos-tickets.pdf" → "Cowboys v Broncos tickets". */
    fun title(fileName: String?): String = fileName.orEmpty().substringAfterLast('/').substringBeforeLast('.')
        .replace('_', ' ').replace('-', ' ').replace(Regex("\\s+"), " ").trim().take(80)

    /** A picture's name as a card's name, unless it's just what the camera or screenshot called it. */
    fun pictureName(fileName: String?): String {
        val t = title(fileName)
        return if (Regex("(?i)^(screenshot|img|pxl|image|photo|dsc|signal|whatsapp image)\\b.*|^[0-9 ]+$").matches(t)) "" else t
    }

    /** One pass per ticket: "Title", or "Title · 1 of 4" when there are several. */
    fun incoming(context: Context, tickets: List<BarcodeImages.Ticket>, title: String): List<Incoming> {
        val base = title.ifEmpty { context.getString(R.string.w_ticket) }
        return tickets.mapIndexed { n, t ->
            val name = if (tickets.size > 1) context.getString(R.string.w_ticket_n_of, base, n + 1, tickets.size) else base
            Incoming(WalletItem(name = name, number = t.found.text, format = t.found.format, kind = WalletItem.PASS, group = ticketGroup(context)), front = t.page)
        }
    }

    /** "Tickets", when that group is in your list. */
    fun ticketGroup(context: Context): String = WalletStore.get(context).groups().firstOrNull { it.equals("Tickets", true) }.orEmpty()
}
