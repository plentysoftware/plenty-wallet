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

    /** Barcodes on the pages of a PDF ticket (the first 6 pages). */
    fun findInPdf(context: Context, bytes: ByteArray): List<Barcodes.Found> {
        val tmp = File(context.cacheDir, "ticket-${System.nanoTime()}.pdf")
        tmp.writeBytes(bytes)
        try {
            ParcelFileDescriptor.open(tmp, ParcelFileDescriptor.MODE_READ_ONLY).use { fd ->
                PdfRenderer(fd).use { pdf ->
                    for (i in 0 until minOf(pdf.pageCount, 6)) {
                        pdf.openPage(i).use { page ->
                            // about 200 dots an inch: enough for a barcode printed small
                            val scale = 200f / 72f
                            val w = (page.width * scale).toInt().coerceAtMost(2400)
                            val h = (page.height * w.toFloat() / page.width).toInt()
                            val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
                            Canvas(bmp).drawColor(Color.WHITE)
                            page.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
                            val found = find(bmp)
                            bmp.recycle()
                            if (found.isNotEmpty()) return found
                        }
                    }
                }
            }
        } finally {
            tmp.delete()
        }
        return emptyList()
    }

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
            Sniff.Kind.PDF, Sniff.Kind.IMAGE -> throw Problem(context.getString(R.string.w_use_add_for_pictures))
            Sniff.Kind.UNKNOWN -> throw Problem(context.getString(R.string.w_unknown_file))
        }
    }

    fun passIncoming(bytes: ByteArray): Incoming {
        val p = PkPass.parse(bytes)
        return Incoming(PkPass.toItem(p, ""), pass = bytes)
    }
}
